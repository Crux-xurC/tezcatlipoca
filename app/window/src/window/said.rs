//! What the window says and passes on: the status line, the selection and the paste, a text floating, a shot.
use super::*;

impl Window {
    pub(super) fn tell(&self, ok: bool, v: Value) {
        let text = match v {
            Value::Null => "ok".to_string(),
            Value::String(s) => s,
            v => v.to_string(),
        };
        self.say(&text, !ok);
    }

    pub(super) fn say(&self, text: &str, bad: bool) {
        self.said.set_text(&text.replace('\n', "  "));
        if bad { self.said.add_css_class("bad") } else { self.said.remove_css_class("bad") }
    }

    // -- copying: the text goes to a command and comes from one (config.json copy, paste), not kept here -------
    /// the terminal named, else the one here; asked from the one here itself, the one before it
    pub(super) fn chosen(&self, a: &Map<String, Value>) -> Res<Rc<Term>> {
        let here = self.here.borrow().clone();
        let other = if here.as_deref().is_some() && here.as_deref() == text(a, "from") { self.was.borrow().clone() } else { here };
        self.term(text(a, "panel").map(str::to_string).or(other).as_deref().unwrap_or(""))
    }

    pub(super) fn selection(&self, a: &Map<String, Value>) -> Res<String> {
        let t = self.chosen(a)?;
        let got = t.view.has_selection().then(|| t.view.text_selected(vte::Format::Text)).flatten().filter(|s| !s.is_empty());
        got.map(String::from).ok_or_else(|| format!("nothing is selected in {}", id(&t.spec)))
    }

    pub(super) fn paste(&self, a: &Map<String, Value>, what: &str) -> Res<()> {
        let t = self.chosen(a)?;
        t.running()?;
        t.view.paste_text(what);
        self.focus(id(&t.spec))
    }

    /// a command of the settings, beside the window; then its answer
    pub(super) fn through(&self, key: &str, input: String, then: impl FnOnce(&Rc<Window>, String) + Send + 'static) {
        let Some(cmd) = words(self.config.get(key)).filter(|c| !c.is_empty()) else { return self.say(&format!("config.json: {key} must be a command, [\"...\"]"), true) };
        let env = self.place.env.clone();
        std::thread::spawn(move || {
            let run = || -> std::io::Result<std::process::Output> {
                let mut c = Command::new(&cmd[0]).args(&cmd[1..]).env_clear().envs(env).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
                if let Some(mut i) = c.stdin.take() {
                    let _ = i.write_all(input.as_bytes());
                }
                c.wait_with_output()
            };
            let (ok, said) = match run() {
                Ok(o) if o.status.success() => (true, String::from_utf8_lossy(&o.stdout).into_owned()),
                Ok(o) => (false, String::from_utf8_lossy(&o.stderr).trim().to_string()),
                Err(e) => (false, format!("{}: {e}", cmd[0])),
            };
            later(move |w| if ok { then(w, said) } else { w.say(if said.is_empty() { "the command failed" } else { &said }, true) });
        });
    }

    /// a text whole, over the window: what a panel shows only a line of (killring's f)
    pub(super) fn float(&self, title: &str, text: &str) {
        self.unfloat();
        let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).margin_top(48).margin_bottom(48).margin_start(64).margin_end(64).build();
        b.add_css_class("float");
        b.set_widget_name(&format!("{title}: {} letters", text.chars().count()));
        let letters = text.chars().count();
        let head = gtk::Label::builder().xalign(0.0).label(format!("{}{letters} letters   Esc q f: close   j k space b g G: scroll", if title.is_empty() { String::new() } else { format!("{title}   ") })).build();
        head.add_css_class("float-title");
        let body = gtk::Label::builder().label(text).xalign(0.0).yalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).selectable(true).build();
        body.add_css_class("float-text");
        let scroll = gtk::ScrolledWindow::builder().child(&body).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build();
        b.append(&head);
        b.append(&scroll);
        self.over.add_overlay(&b);
        body.set_selectable(false); // focus on the scroller, not a selection of all the text
        scroll.set_focusable(true);
        scroll.grab_focus();
        body.set_selectable(true);
        self.floating.replace(Some((b, scroll)));
    }

    pub(super) fn unfloat(&self) {
        if let Some((b, _)) = self.floating.take() {
            self.over.remove_overlay(&b);
            let here = self.here.borrow().clone(); // not borrowed past here: focus marks it
            if let Some(i) = here {
                let _ = self.focus(&i);
            }
        }
    }

    pub(super) fn copy(&self) {
        match self.selection(&Map::new()) {
            Err(e) => self.say(&e, true),
            Ok(text) => {
                self.win.clipboard().set_text(&text);
                let n = text.chars().count();
                self.through("copy", text, move |w, _| w.say(&format!("copied: {n} letters"), false));
            }
        }
    }

    pub(super) fn paste_newest(&self) {
        let at: Map<String, Value> = self.here.borrow().iter().map(|i| ("panel".to_string(), json!(i))).collect();
        self.through("paste", String::new(), move |w, text| {
            if let Err(e) = w.paste(&at, &text) {
                w.say(&e, true);
            }
        });
    }

    pub(super) fn shot(&self, path: &str) -> Res<Value> {
        let child = self.win.child().ok_or("no window")?;
        let (w, h) = (child.width(), child.height());
        let snap = gtk::Snapshot::new();
        gtk::WidgetPaintable::new(Some(&child)).snapshot(&snap, w as f64, h as f64);
        let node = snap.to_node().ok_or("nothing is drawn yet")?;
        let texture = self.win.renderer().ok_or("nothing is drawn yet")?.render_texture(&node, Some(&graphene::Rect::new(0.0, 0.0, w as f32, h as f32)));
        texture.save_to_png(path).map_err(|e| format!("not written: {path}: {e}"))?;
        let path = std::path::absolute(path).map_err(|e| e.to_string())?;
        Ok(json!({"path": path, "width": w, "height": h}))
    }
}
