//! Keys and the input line: the lead key, the line's past and its completion, the dock.
use super::*;

/// the words after skin
const SKIN_WORDS: [&str; 29] = [
    "primary", "secondary", "tertiary", "main", "sub", "tert", "axis", "equal", "zoom", "unzoom", "add", "del", "switch", "focus",
    "fold", "unfold", "name", "save", "read", "list", "window", "dock", "help", "line", "color", "move", "hide", "show", "under",
];

/// the longest beginning they all have
fn common(words: &[String]) -> String {
    let Some(first) = words.first() else { return String::new() };
    let mut n = first.len();
    for w in words {
        n = n.min(first.bytes().zip(w.bytes()).take_while(|(a, b)| a == b).count());
    }
    while !first.is_char_boundary(n) {
        n -= 1;
    }
    first[..n].to_string()
}

impl Window {
    // -- keys and the line --------------------------------------------------------------
    /// -> is the key the window's
    pub(super) fn key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> bool {
        self.ungreet();
        let mods = state & gtk::accelerator_get_default_mod_mask();
        let floating = self.floating.borrow().clone(); // not borrowed past here: unfloat takes it
        if let Some((_, scroll)) = floating && mods.is_empty() {
            let v = scroll.vadjustment();
            let by = match key {
                gdk::Key::Escape | gdk::Key::q | gdk::Key::f => {
                    self.unfloat();
                    return true;
                }
                gdk::Key::j | gdk::Key::Down => Some(v.step_increment().max(24.0)),
                gdk::Key::k | gdk::Key::Up => Some(-v.step_increment().max(24.0)),
                gdk::Key::space | gdk::Key::Page_Down => Some(v.page_increment()),
                gdk::Key::b | gdk::Key::Page_Up => Some(-v.page_increment()),
                gdk::Key::g => Some(-v.upper()),
                gdk::Key::G => Some(v.upper()),
                _ => None, // the lead key and the rest as ever
            };
            if let Some(by) = by {
                v.set_value(v.value() + by);
                return true;
            }
        }
        if self.leading.get() {
            if matches!(key, gdk::Key::Shift_L | gdk::Key::Shift_R) {
                return false; // on the way to : or =
            }
            self.leading.set(false);
            let ch = key.to_unicode().unwrap_or('\0');
            self.dock_hit(ch);
            self.led(ch);
            return true;
        }
        if key == self.lead.0 && mods == self.lead.1 {
            self.leading.set(true);
            if let Some(d) = self.dock.borrow().as_ref() {
                d.leading(true);
            }
            return true;
        }
        if !(self.entry.has_focus() || gtk::prelude::GtkWindowExt::focus(&self.win).is_some_and(|w| w.is::<gtk::Text>())) {
            return false;
        }
        if self.composing.get() {
            return false;
        }
        // (the focus is in the line's text, not the entry itself)
        if key == gdk::Key::Tab && mods.is_empty() {
            self.complete();
            return true;
        }
        let (past, at) = &mut *self.past.borrow_mut();
        match key {
            gdk::Key::Escape => self.leave(),
            gdk::Key::Up | gdk::Key::Down if !past.is_empty() => {
                if *at == past.len() {
                    self.prefix.replace(self.entry.text().to_string());
                }
                let prefix = self.prefix.borrow().clone();
                let fits = |i: &usize| past[*i].starts_with(&prefix);
                *at = if key == gdk::Key::Up { (0..*at).rev().find(fits).unwrap_or(*at) } else { (*at + 1..past.len()).find(fits).unwrap_or(past.len()) };
                self.entry.set_text(past.get(*at).map_or(prefix.as_str(), String::as_str));
                self.entry.set_position(-1);
            }
            _ => return false,
        }
        true
    }

    /// the key after the lead key
    pub(super) fn led(self: &Rc<Self>, ch: char) {
        let zoomed = self.board.with(|s| s.before.is_some());
        let line: &[&str] = match ch {
            'h' => &["focus", "x", "-"],
            'l' => &["focus", "x"],
            'j' => &["focus", "y"],
            'k' => &["focus", "y", "-"],
            '=' => &["equal"],
            'z' if zoomed => &["unzoom"],
            'z' => &["zoom"],
            'f' => &["fold"],
            '?' => {
                let keys: Vec<String> = LEAD.iter().map(|(k, w)| format!("{k} {w}")).collect();
                return self.say(&format!("{}, then: 1-9 a panel  {}", self.config["lead"].as_str().unwrap_or(""), keys.join("  ")), false);
            }
            '0' => {
                if let Some(d) = self.dock.borrow().as_ref() {
                    d.view.set_visible(!d.view.is_visible());
                }
                return;
            }
            ':' => {
                self.entry.set_visible(true);
                self.entry.grab_focus();
                return;
            }
            '1'..='9' => {
                let i = self.board.with(|s| s.ids().get(ch as usize - '1' as usize).cloned());
                if let Some(Err(e)) = i.map(|i| self.go_to(&i)) {
                    self.say(&e, true);
                }
                return;
            }
            'y' => return self.copy(),
            'p' => return self.paste_newest(),
            'v' => {
                match self.chosen(&Map::new()) {
                    Ok(t) => t.view.paste_clipboard(),
                    Err(e) => self.say(&e, true),
                }
                return;
            }
            _ => return,
        };
        match self.skin(line, false) {
            Ok(v) => self.tell(true, v),
            Err(e) => self.tell(false, e.into()),
        }
    }

    pub(super) fn leave(&self) {
        self.entry.set_visible(self.config["line"] != "lead");
        let here = self.here.borrow().clone();
        let _ = here.map(|i| self.focus(&i));
    }

    pub(super) fn entered(self: &Rc<Self>) {
        let line = self.entry.text().to_string();
        if line.trim().is_empty() {
            return;
        }
        self.entry.set_text("");
        {
            let (past, at) = &mut *self.past.borrow_mut();
            past.retain(|x| *x != line);
            let over = past.len().saturating_sub(99);
            past.drain(..over);
            past.push(line.clone());
            *at = past.len();
        }
        if self.config["line"] == "lead" {
            self.leave();
        }
        let w = Rc::downgrade(self);
        self.ask("line", json!({"text": line, "cwd": self.place.cwd}), Box::new(move |ok, v| {
            if let Some(w) = w.upgrade() {
                w.tell(ok, v);
                w.learn();
            }
        }));
    }

    pub(super) fn dock_hit(&self, ch: char) {
        if let Some(d) = self.dock.borrow().as_ref() {
            d.leading(false);
            d.hit(ch);
        }
    }

    /// the verbs, from the bus (what it and the window take now)
    pub(super) fn learn(self: &Rc<Self>) {
        let w = Rc::downgrade(self);
        self.ask("verbs", json!({}), Box::new(move |ok, v| {
            if let (true, Some(w), Value::Object(v)) = (ok, w.upgrade(), v) {
                let mut all: Vec<String> = v.keys().cloned().chain(["skin!", "intent!", "xipe"].map(String::from)).collect();
                all.sort();
                all.dedup();
                w.verbs.replace(all);
            }
        }));
    }

    /// Tab: the word at the end of the line, from the verbs, skin's words, the panels, the kinds of panels, the skins
    pub(super) fn complete(&self) {
        let text = self.entry.text().to_string();
        let words: Vec<&str> = text.split_whitespace().collect();
        let (done, part) = if text.is_empty() || text.ends_with(' ') { (&words[..], "") } else { (&words[..words.len() - 1], *words.last().unwrap()) };
        let ids = || self.board.with(|s| s.ids());
        let kinds = || self.config["panels"].as_object().map_or(vec![], |p| p.keys().cloned().collect());
        let from: Vec<String> = match done {
            [] => self.verbs.borrow().clone(),
            ["skin" | "skin!"] => SKIN_WORDS.map(String::from).to_vec(),
            ["skin" | "skin!", "add", ..] => [kinds(), vec!["line".into()]].concat(),
            ["skin" | "skin!", "read"] => self.skins(),
            ["skin" | "skin!", "focus" | "del" | "save" | "move" | "hide" | "under"] => ids(),
            ["skin" | "skin!", "show"] => self.board.with(|s| s.hidden.iter().map(|p| id(p).to_string()).collect()),
            ["skin" | "skin!", "fold" | "unfold"] => [ids(), vec!["all".into()]].concat(),
            ["skin" | "skin!", "switch"] => ["ver", "hor", "ter"].map(String::from).to_vec(),
            ["skin" | "skin!", "axis"] => ["h", "v"].map(String::from).to_vec(),
            ["skin" | "skin!", "window"] => ["max", "full", "normal"].map(String::from).to_vec(),
            ["skin" | "skin!", "dock"] => ["on", "off"].map(String::from).to_vec(),
            ["skin" | "skin!", "color" | "colour"] => [COLOURS.map(String::from).to_vec(), ids()].concat(),
            ["skin" | "skin!", "color" | "colour", w] if !COLOURS.contains(w) => COLOURS.map(String::from).to_vec(),
            ["focus" | "send" | "read" | "selection" | "paste" | "spawn" | "row" | "close" | "halt"] => ids(),
            ["table"] => ["tzp:panels", "tzp:verbs", "xipe:functions", "xipe:rows", "xipe:classes"].map(String::from).to_vec(),
            _ => vec![],
        };
        let fits: Vec<String> = from.into_iter().filter(|w| w.starts_with(part)).collect();
        let head = text[..text.len() - part.len()].to_string();
        match fits.len() {
            0 => self.say(&format!("nothing to complete {part:?} with"), true),
            1 => {
                self.entry.set_text(&format!("{head}{} ", fits[0]));
                self.entry.set_position(-1);
            }
            _ => {
                self.entry.set_text(&format!("{head}{}", common(&fits)));
                self.entry.set_position(-1);
                self.say(&fits.join("  "), false);
            }
        }
    }
}
