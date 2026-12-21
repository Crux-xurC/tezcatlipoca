//! The dock: a keyboard of what follows the lead key, as tezcatl's virtual keyboard is in its frame's dock. The keys that do
//! something after the lead key are written with what they do (a number: the panel it goes to); after the lead key they light
//! up, and a key pressed (or clicked: the same as typing it after the lead key) flashes.
use gtk::{glib, prelude::*};
use std::collections::HashMap;
use std::rc::Rc;

pub const CSS: &str = "
.dock { padding: 2px 4px; background: #120a26; }
.dock button { padding: 0 2px; margin: 1px; min-width: 38px; min-height: 26px; border-radius: 3px; background: #17112a;
  border: 1px solid #2a2340; color: #4d4466; box-shadow: none; }
.dock button.bound { color: #b3a6d9; border-color: #39324f; }
.dock.leading button.bound { background: #2a1f4a; border-color: #b99cff; color: #fff; }
.dock.leading button.lead { background: #b99cff; color: #120a26; }
.dock button.hit { background: #b99cff; color: #120a26; }
.dock .key { font-size: 11px; font-weight: bold; } .dock .cap { font-size: 8px; }
";

/// the keys after the lead key and what they do (the numbers are the panels')
pub const LEAD: [(char, &str); 13] = [
    ('h', "←"), ('j', "↓"), ('k', "↑"), ('l', "→"), ('z', "zoom"), ('=', "equal"), (':', "line"), ('f', "fold"),
    ('y', "copy"), ('p', "paste"), ('v', "clip"), ('?', "keys"), ('0', "dock"),
];

const ROWS: [&str; 4] = ["1234567890-=", "qwertyuiop", "asdfghjkl;:", "zxcvbnm,./?"];

pub struct Dock {
    pub view: gtk::Box,
    keys: HashMap<char, (gtk::Button, gtk::Label)>,
}

impl Dock {
    pub fn new(lead: &str, on: impl Fn(char) + 'static) -> Rc<Dock> {
        let view = gtk::Box::new(gtk::Orientation::Vertical, 0);
        view.add_css_class("dock");
        let on = Rc::new(on);
        let mut keys = HashMap::new();
        for (n, row) in ROWS.iter().enumerate() {
            let line = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            line.set_margin_start(n as i32 * 12);
            if n == 0 {
                let b = gtk::Button::builder().label(lead).focus_on_click(false).can_focus(false).build();
                b.add_css_class("lead");
                b.add_css_class("bound");
                b.set_tooltip_text(Some("the lead key: then one of these"));
                line.append(&b);
            }
            for ch in row.chars() {
                let (key, cap) = (gtk::Label::new(Some(&ch.to_string())), gtk::Label::new(None));
                key.add_css_class("key");
                cap.add_css_class("cap");
                cap.set_max_width_chars(6);
                cap.set_ellipsize(gtk::pango::EllipsizeMode::End);
                let inner = gtk::Box::new(gtk::Orientation::Vertical, 0);
                inner.append(&key);
                inner.append(&cap);
                let b = gtk::Button::builder().child(&inner).focus_on_click(false).can_focus(false).build();
                b.connect_clicked(glib::clone!(#[strong] on, move |_| on(ch)));
                line.append(&b);
                keys.insert(ch, (b, cap));
            }
            view.append(&line);
        }
        let d = Rc::new(Dock { view, keys });
        for (ch, what) in LEAD {
            d.bind(ch, what);
        }
        d
    }

    fn bind(&self, ch: char, what: &str) {
        if let Some((b, cap)) = self.keys.get(&ch) {
            cap.set_text(what);
            b.set_tooltip_text(Some(&format!("lead, {ch}: {what}")));
            if what.is_empty() { b.remove_css_class("bound") } else { b.add_css_class("bound") }
        }
    }

    /// the panels 1 to 9 by their names
    pub fn panels(&self, ids: &[(String, bool)]) {
        for n in 1..=9 {
            let ch = char::from_digit(n, 10).unwrap();
            let name = ids.get(n as usize - 1).map_or(String::new(), |(i, fold)| if *fold { format!("▸{i}") } else { i.clone() });
            self.bind(ch, &name);
        }
    }

    pub fn leading(&self, on: bool) {
        if on { self.view.add_css_class("leading") } else { self.view.remove_css_class("leading") }
    }

    pub fn hit(&self, ch: char) {
        if let Some((b, _)) = self.keys.get(&ch) {
            b.add_css_class("hit");
            glib::timeout_add_local_once(std::time::Duration::from_millis(400), glib::clone!(#[weak] b, move || b.remove_css_class("hit")));
        }
    }
}
