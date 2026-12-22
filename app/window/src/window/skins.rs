//! The skin as the window carries it out: saved and read, changed, and the panels' colours and pictures painted.
use super::*;

impl Window {
    // -- the skin -------------------------------------------------------------------------
    /// a saved skin's name (yours first, then the ones shipped), or a path to a file
    pub(super) fn skin_file(&self, name: &str) -> Res<PathBuf> {
        if !good(name) {
            return Ok(std::path::absolute(home(name)).unwrap_or_else(|_| name.into()));
        }
        let at = [skins_dir(), self.app_dir.join("layouts")].map(|d| d.join(format!("{name}.json")));
        at.into_iter().find(|p| name != "config" && p.exists()).ok_or_else(|| format!("no skin {name} ({})", self.skins().join(", ")))
    }

    pub(super) fn skins(&self) -> Vec<String> {
        let mut out: Vec<String> = [skins_dir(), self.app_dir.join("layouts")].iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten()
            .filter_map(|f| f.file_name().to_str()?.strip_suffix(".json").map(str::to_string)).filter(|n| n != "config" && !n.starts_with('.')).collect();
        out.sort();
        out.dedup();
        out
    }

    /// the skin with what its panels hold now (a picture shown since)
    pub(super) fn current(&self) -> Skin {
        let mut skin = self.board.with(|s| s.clone());
        let panels = self.panels.borrow();
        for p in skin.columns.iter_mut().flatten().flat_map(|c| c.parts.iter_mut()).chain(skin.hidden.iter_mut()) {
            if let Some(now) = panels.get(id(p)) {
                let fold = p.get("fold").cloned();
                p.extend(now.spec());
                // folded or not is the skin's
                match fold {
                    Some(f) => p.insert("fold".into(), f),
                    None => p.shift_remove("fold"),
                };
            }
        }
        skin
    }

    pub(super) fn skin(self: &Rc<Self>, words: &[&str], force: bool) -> Res<Value> {
        match words {
            ["help", ..] => return Ok(format!("skin {HELP}").into()),
            ["list"] => return Ok(json!(self.skins())),
            ["window", a @ ..] => return self.size(a).map(|_| Value::Null),
            ["dock", on @ ("on" | "off")] => {
                if let Some(d) = self.dock.borrow().as_ref() {
                    d.view.set_visible(*on == "on");
                }
                return Ok(Value::Null);
            }
            ["dock", ..] => return Err("skin dock on | off".into()),
            ["color" | "colour", .., value] if *value != "none" && !COLOURS.contains(value) && gdk::RGBA::parse(*value).is_err() => {
                return Err(format!("no colour {value} (#rrggbb, #rgb, a name such as orange, or none)"));
            }
            ["read", name] => {
                self.change(Skin::new(&read_json(&self.skin_file(name)?)?)?, force)?;
                if self.here.borrow().is_none() && let Some(i) = self.first_open() {
                    self.focus(&i)?;
                }
            }
            ["read", ..] => return Err("skin read <name>".into()),
            ["save"] => return self.save(&self.board.with(|s| s.name.clone())),
            ["save", name] => return self.save(name),
            ["save", ..] => return Err("skin save [name]".into()),
            _ => {
                let mut new = self.current();
                let goal = new.command(words, self.here.borrow().as_deref(), self.config["panels"].as_object().unwrap())?;
                self.change(new, force)?;
                if let Some(goal) = goal {
                    self.go_to(&goal)?;
                }
            }
        }
        Ok(self.board.with(|s| s.said()).into())
    }

    pub(super) fn save(&self, name: &str) -> Res<Value> {
        if !good(name) {
            return Err("a name of letters, digits, _ - (skin save <name>)".into());
        }
        let mut skin = self.current();
        skin.restore(); // a zoom is for now, not for the file
        skin.name = name.to_string();
        self.board.with(|s| s.name = name.to_string());
        let (path, tmp) = (skins_dir().join(format!("{name}.json")), skins_dir().join(format!(".skin-{}", std::process::id())));
        let text = serde_json::to_string_pretty(&skin.doc()).unwrap();
        std::fs::create_dir_all(skins_dir()).and_then(|_| std::fs::write(&tmp, text)).and_then(|_| std::fs::rename(&tmp, &path))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(json!(path))
    }

    pub(super) fn size(&self, a: &[&str]) -> Res<()> {
        let pixels = |s: &str| s.parse::<i32>().ok().filter(|n| (100..100_000).contains(n));
        let normal = || {
            self.win.unfullscreen();
            self.win.unmaximize();
        };
        match a {
            ["max"] => self.win.maximize(),
            ["full"] => self.win.fullscreen(),
            ["normal"] => normal(),
            _ => {
                let wh = if let [wh] = a { wh.split_once('x') } else { None };
                let wh = wh.and_then(|(w, h)| pixels(w).zip(pixels(h)));
                let (w, h) = wh.ok_or("skin window 1400x900 | max | full | normal")?;
                normal();
                self.win.set_default_size(w, h);
            }
        }
        Ok(())
    }

    /// the window made as the skin says: the panels that stay go on, new ones start, the others end
    pub(super) fn change(self: &Rc<Self>, skin: Skin, force: bool) -> Res<()> {
        let looks = self.looks(&skin)?;
        let had: Vec<(String, Panel)> = self.panels.borrow().iter().map(|(i, p)| (i.clone(), p.clone())).collect();
        let hidden = |i: &str| skin.hidden.iter().any(|p| id(p) == i);
        let stays = |i: &str, p: &Panel| skin.all().any(|s| id(s) == i && bare(s) == bare(&p.spec()) && (folded(s) || hidden(i) || !matches!(p, Panel::Later(..))));
        let gone: Vec<&(String, Panel)> = had.iter().filter(|(i, p)| !stays(i, p)).collect();
        for (i, p) in &gone {
            if let (Panel::Term(t), false) = (p, force) && let Some(why) = t.busy() {
                return Err(format!("{i}: {why} (halt {i} ends it first; skin! closes it all the same)"));
            }
        }
        let mut new: Vec<(String, Panel)> = vec![];
        for spec in skin.all() {
            let i = id(spec);
            if had.iter().any(|(h, _)| h == i) && !gone.iter().any(|(g, _)| g == i) {
                continue;
            }
            let made = if folded(spec) || hidden(i) { Ok(Panel::Later(bare(spec), gtk::Box::new(gtk::Orientation::Vertical, 0))) } else { self.make(bare(spec)) };
            match made {
                Ok(p) => new.push((i.to_string(), p)),
                Err(e) => {
                    new.iter().for_each(|(_, p)| p.end());
                    return Err(e);
                }
            }
        }
        for (i, p) in gone {
            p.end();
            self.panels.borrow_mut().remove(i);
            self.boxes.borrow_mut().remove(i);
            if self.here.borrow().as_ref() == Some(i) {
                self.here.replace(None);
            }
            self.board.remove(i);
        }
        for (i, p) in new {
            self.put(&i, p);
        }
        let catalogue = self.config["panels"].as_object().unwrap();
        for (n, (i, at, fold)) in skin.places().iter().enumerate() {
            let boxes = self.boxes.borrow();
            let Some((b, name)) = boxes.get(i) else { continue };
            let own = skin.get(i).and_then(|p| p.get("doc")).and_then(Value::as_str);
            let doc = own.or_else(|| kind(catalogue, i).and_then(|k| k.get("doc")).and_then(Value::as_str)).unwrap_or("");
            // folded: the name bar says what it is, a click opens it
            name.set_text(&if *fold && !doc.is_empty() { format!("▸ {} {i}  {doc}", n + 1) } else if *fold { format!("▸ {} {i}", n + 1) } else { format!("{} {i}", n + 1) });
            name.set_tooltip_text(Some(&format!("{at}{}", if doc.is_empty() { String::new() } else { format!(": {doc}") })));
            if let Some(view) = self.panels.borrow().get(i).map(Panel::view) {
                view.set_visible(!fold);
            }
            if *fold { b.add_css_class("folded") } else { b.remove_css_class("folded") }
        }
        for (i, (b, _)) in self.boxes.borrow().iter() {
            b.set_visible(!hidden(i));
        }
        self.paint(&looks);
        if let Some(d) = self.dock.borrow().as_ref() {
            d.panels(&skin.places().into_iter().map(|(i, _, f)| (i, f)).collect::<Vec<_>>());
        }
        self.board.with(|s| *s = skin);
        self.board.queue_resize();
        Ok(())
    }

    /// each panel's colours (COLOURS): the skin's (skin color), else its kind's in the settings' panels, else the settings'
    /// (glow); refused whole if one is not a colour
    pub(super) fn looks(&self, skin: &Skin) -> Res<Vec<Looks>> {
        let catalogue = self.config["panels"].as_object().unwrap();
        let one = |i: String| {
            let from = |s: Option<&Spec>, key: &str| s.and_then(|s| s.get(key)).and_then(Value::as_str).filter(|v| !v.is_empty()).map(str::to_string);
            let pick = |key: &str| from(skin.get(&i), key).or_else(|| from(kind(catalogue, &i), key)).or_else(|| from((key == "glow").then_some(&self.config), key));
            let mut out = [const { None }; 5];
            for (n, key) in COLOURS.iter().enumerate() {
                if let Some(v) = pick(key) {
                    out[n] = Some(gdk::RGBA::parse(&v).map_err(|_| format!("{i}: {key}: no colour {v}"))?);
                }
            }
            // a picture gone (tzp grid del) is none: the panel as it is without
            let under = pick("under").map(|p| PathBuf::from(term::home(&p))).filter(|p| p.is_file()).map(|p| {
                let grid = std::fs::read(&p).is_ok_and(|b| b.windows(13).any(|w| w == b"data-tzp-grid"));
                (p, grid)
            });
            Ok((i, out, under))
        };
        skin.ids().into_iter().map(one).collect()
    }

    /// the frame, the name bar and the background by CSS, a terminal's letters by VTE
    pub(super) fn paint(&self, looks: &[Looks]) {
        let mut css = String::new();
        for (i, [frame, bar, text, back, glow], under) in looks {
            let class = format!("c-{}", i.bytes().map(|b| format!("{b:02x}")).collect::<String>());
            if let Some((b, _)) = self.boxes.borrow().get(i) {
                b.add_css_class(&class);
            }
            if let Some(f) = frame {
                let light = |c: f32| c + (1.0 - c) * 0.45;
                let here = gdk::RGBA::new(light(f.red()), light(f.green()), light(f.blue()), f.alpha());
                css += &format!(".panel.{class} {{ border-color: {f}; }} .panel.{class}.here {{ border-color: {here}; }}\n");
            }
            if let Some(c) = bar {
                css += &format!(".panel.{class} > .name {{ background: {c}; }}\n");
            }
            if let Some(c) = back {
                css += &format!(".panel.{class} {{ background: {c}; }}\n");
            }
            if let Some(c) = glow {
                let faint = gdk::RGBA::new(c.red(), c.green(), c.blue(), c.alpha() * 0.7);
                css += &format!(".panel.{class} vte-terminal {{ background: none; filter: drop-shadow(0 0 2px {c}) drop-shadow(0 0 6px {faint}); }}\n");
            }
            // under the letters: the terminal's background clear, the picture on the background's colour (CSS, from the
            // corner of the letters' first cell: a grid's cells are the letters')
            if let Some((path, grid)) = under {
                let url = gtk::gio::File::for_path(path).uri();
                let below = back.map(|c| c.to_string()).unwrap_or("black".into());
                let repeat = if *grid { "repeat" } else { "no-repeat" };
                css += &format!(".panel.{class} vte-terminal {{ background-color: {below}; background-image: url(\"{url}\"); \
                                 background-repeat: {repeat}; background-origin: content-box; background-position: 0 0; }}\n");
            }
            if let Some(Panel::Term(t)) = self.panels.borrow().get(i) {
                let clear = gdk::RGBA::new(0.0, 0.0, 0.0, 0.0);
                term::paint(&t.view, text.as_ref(), if under.is_some() { Some(&clear) } else { back.as_ref() }, glow.is_some());
            }
        }
        self.colours.load_from_string(&css);
    }
}

pub(super) fn good(name: &str) -> bool {
    Regex::new("^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$").unwrap().is_match(name)
}
