//! The window's end of the bus: the picture of the start, what is heard, and the verbs the window takes on.
use super::*;

impl Window {
    /// the picture of the start, over the window; it takes no input, and goes by itself or with the first key
    pub(super) fn greet(self: &Rc<Self>) {
        let shown = self.config.get("splash_seconds").and_then(Value::as_f64).unwrap_or(0.0);
        let Some(path) = text(&self.config, "splash").map(|p| self.app_dir.join(home(p))).filter(|p| p.is_file() && shown > 0.0) else { return };
        let picture = gtk::Picture::builder().content_fit(gtk::ContentFit::ScaleDown).can_shrink(true).hexpand(true).vexpand(true)
            .margin_start(40).margin_end(40).build();
        picture.set_filename(Some(path));
        let b = gtk::Box::builder().can_target(false).build();
        b.add_css_class("splash");
        b.append(&picture);
        self.over.add_overlay(&b);
        let fade = if gtk::Settings::default().is_some_and(|s| s.is_gtk_enable_animations()) { 0.4 } else { 0.0 };
        let began = Cell::new(None); // counted from the first frame, not from the start
        b.add_tick_callback(glib::clone!(#[weak(rename_to = w)] self, #[upgrade_or] glib::ControlFlow::Break, move |b, clock| {
            let t = clock.frame_time();
            let left = shown + fade - (t - began.get().unwrap_or(t)) as f64 / 1e6;
            began.set(began.get().or(Some(t)));
            if left <= 0.0 {
                w.ungreet();
                return glib::ControlFlow::Break;
            }
            b.set_opacity(if fade > 0.0 { (left / fade).min(1.0) } else { 1.0 });
            glib::ControlFlow::Continue
        }));
        self.splash.replace(Some(b));
    }

    pub(super) fn ungreet(&self) {
        if let Some(b) = self.splash.take() {
            self.over.remove_overlay(&b);
        }
    }

    // -- the bus ----------------------------------------------------------------------------
    pub(super) fn heard(self: &Rc<Self>, h: Heard) {
        match h {
            Heard::Again => self.say("the bus is there again", false),
            Heard::Lost => {
                self.say("the bus ended: tzp bus start", true);
                let waiting = self.waiting.take();
                waiting.into_values().for_each(|then| then(false, "the bus ended before it answered".into()));
            }
            Heard::Line(m) if m.get("call").is_some() => {
                let none = Map::new();
                let out = self.verb(m["verb"].as_str().unwrap_or(""), m["args"].as_object().unwrap_or(&none));
                let out = match out {
                    Ok(v) => json!({"answer": m["call"], "ok": true, "result": v}),
                    Err(e) => json!({"answer": m["call"], "ok": false, "error": e}),
                };
                self.send(&out);
            }
            Heard::Line(m) if m.get("topic").is_some() => {
                let all: Vec<Panel> = self.panels.borrow().values().cloned().collect();
                for p in all {
                    if let Panel::Scene(s) = p && let Some(p) = s.picture.borrow().as_ref() {
                        p.event(&m["data"]);
                    }
                }
            }
            Heard::Line(m) => {
                let then = m["id"].as_str().and_then(|i| self.waiting.borrow_mut().remove(i));
                if let Some(then) = then {
                    let ok = m["ok"] == true;
                    then(ok, m.get(if ok { "result" } else { "error" }).cloned().unwrap_or_default());
                }
            }
        }
    }

    pub(super) fn send(&self, m: &Value) -> bool {
        self.link.borrow().as_ref().is_some_and(|l| l.send(m))
    }

    pub(super) fn ask(&self, verb: &str, args: Value, then: Then) {
        self.asked.set(self.asked.get() + 1);
        let rid = format!("w{}", self.asked.get());
        self.waiting.borrow_mut().insert(rid.clone(), then);
        if !self.send(&json!({"id": rid, "verb": verb, "args": args})) {
            let then = self.waiting.borrow_mut().remove(&rid);
            if let Some(then) = then {
                then(false, "no bus: tzp bus start".into());
            }
        }
    }

    pub(super) fn verb(self: &Rc<Self>, verb: &str, a: &Map<String, Value>) -> Res<Value> {
        let none = |_: ()| Value::Null;
        match verb {
            "panels" => Ok(self.said_panels()),
            "skin" => {
                let w = words(a.get("words")).unwrap_or_default();
                self.skin(&w.iter().map(String::as_str).collect::<Vec<_>>(), a.get("force") == Some(&Value::Bool(true)))
            }
            "focus" => self.go_to(need(a, "panel")?).map(none),
            "send" => {
                let t = self.term(need(a, "to")?)?;
                t.running()?;
                let enter = !matches!(a.get("enter"), Some(Value::Bool(false))) && !text(a, "enter").is_some_and(|s| s.eq_ignore_ascii_case("false"));
                t.view.feed_child(format!("{}{}", need(a, "text")?, if enter { "\r" } else { "" }).as_bytes());
                Ok(Value::Null)
            }
            "row" => Ok(self.term(need(a, "panel")?)?.row().into()),
            "read" => {
                let from = a.get("from").filter(|v| !v.is_null());
                let from = from.map(|v| v.as_i64().or_else(|| v.as_str()?.parse().ok()).ok_or("from: a row, a number")).transpose()?;
                Ok(self.term(need(a, "panel")?)?.text(from).into())
            }
            "selection" => self.selection(a).map(Value::from),
            "paste" => self.paste(a, need(a, "text")?).map(none),
            "spawn" => {
                let cmd = match a.get("cmd") {
                    Some(Value::String(s)) => glib::shell_parse_argv(s).map_err(|e| e.to_string())?.iter().map(|w| w.to_string_lossy().into_owned()).collect(),
                    v => words(v).ok_or("\"cmd\" is needed")?,
                };
                let panel = need(a, "panel")?;
                self.unfold(panel)?; // a table asked for is to be seen
                self.term(panel)?.give(&self.place, &cmd, text(a, "cwd")).map(none)
            }
            "float" => match a.get("text").and_then(Value::as_str) {
                Some(t) => {
                    self.float(text(a, "title").unwrap_or(""), t);
                    Ok(Value::Null)
                }
                // no text: what floats now, if anything
                None => Ok(self.floating.borrow().as_ref().map_or(Value::Null, |(b, _)| json!(b.widget_name().to_string()))),
            },
            "halt" => {
                let t = self.term(need(a, "panel")?)?;
                t.running()?;
                t.end();
                Ok(Value::Null)
            }
            "show" => {
                let path = self.find(need(a, "scene")?)?;
                let ids = text(a, "panel").map_or_else(|| self.board.with(|s| s.ids()), |p| vec![p.to_string()]);
                let panels = self.panels.borrow();
                let scene = ids.iter().find_map(|i| if let Some(Panel::Scene(s)) = panels.get(i) { Some(s.clone()) } else { None });
                drop(panels);
                scene.ok_or("no picture panel")?.show(&path).map(none)
            }
            "shot" => self.shot(need(a, "path")?),
            "catalogue" => Ok(self.config["panels"].clone()),
            "panel" => {
                let spec = a.get("spec").and_then(Value::as_object).ok_or("\"spec\" is needed: {\"id\": ..., ...}")?.clone();
                let place = text(a, "place").unwrap_or("");
                let words: Vec<&str> = place.split_whitespace().collect();
                let mut new = self.current();
                let i = new.put(&words, spec, self.here.borrow().as_deref().unwrap_or(""))?;
                self.change(new, false)?;
                Ok(json!({"id": i, "place": self.board.with(|s| s.place(&i).map(|p| s.shown(p)))}))
            }
            "prompt" => {
                self.entry.set_visible(true);
                self.entry.set_text(text(a, "text").unwrap_or(""));
                self.entry.grab_focus();
                self.entry.set_position(-1);
                Ok(Value::Null)
            }
            _ => Err(format!("no verb {verb}")),
        }
    }

    pub(super) fn said_panels(&self) -> Value {
        let here = self.here.borrow().clone();
        let panels = self.panels.borrow();
        let one = |i: String| {
            let (kind, info) = panels.get(&i)?.info();
            let at = self.boxes.borrow().get(&i).and_then(|(b, _)| b.compute_bounds(&self.board)).unwrap_or(graphene::Rect::zero());
            let rect = [at.x(), at.y(), at.width(), at.height()].map(|n| n.round() as i64);
            let (at, fold) = self.board.with(|s| s.place(&i).map(|p| (s.shown(p), s.get(&i).is_some_and(folded)))).unwrap_or_default();
            let hidden = self.board.with(|s| s.hidden.iter().any(|p| id(p) == i));
            let mut out = json!({"kind": kind, "here": here.as_deref() == Some(&i), "rect": rect, "place": at, "fold": fold, "hidden": hidden});
            out.as_object_mut()?.extend(info.as_object()?.clone());
            Some((i, out))
        };
        Value::Object(self.board.with(|s| s.all().map(|p| id(p).to_string()).collect::<Vec<_>>()).into_iter().filter_map(one).collect())
    }
}
