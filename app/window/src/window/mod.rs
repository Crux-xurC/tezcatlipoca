//! The window: the panels (terminals and pictures) as the skin says, the input line and the keys. It takes its verbs on at
//! the bus, which brings it what others ask; what needs no window is the bus's (bus/lib/verbs.ex).
mod bus;
mod keys;
mod panels;
mod said;
mod skins;

use crate::board::Board;
use crate::dock::{self, Dock, LEAD};
use crate::link::{Heard, Link};
use crate::picture::Picture;
use crate::skin::{COLOURS, HELP, Res, Skin, Spec, folded, id};
use crate::term::{self, Place, Term, home, words};
use gtk::{gdk, glib, graphene, prelude::*};
use regex_lite::Regex;
use serde_json::{Map, Value, json};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::rc::Rc;
use vte::prelude::*;

const CSS: &str = "
.panel { border: 1px solid #39324f; } .panel.here { border-color: #b99cff; }
.panel.dark { background: #000; }
.picture { background: #120a26; }
.splash { background: radial-gradient(ellipse at center, #e6dff5 0%, #a799d0 45%, #120a26 100%); }
.name { padding: 0 6px; font-size: 11px; color: #b3a6d9; background: #17112a; } .here > .name { color: #fff; }
.folded { background: #17112a; } .bottom { background: #17112a; }
.folded > .name { color: #8d80b5; background: #1e1636; min-height: 20px; } .folded.here > .name { color: #fff; }
.line { border-radius: 0; min-height: 26px; }
.float { background: rgba(18, 10, 38, 0.97); border: 1px solid #b99cff; border-radius: 6px; padding: 8px 12px; }
.float-title { color: #b3a6d9; font-size: 12px; padding-bottom: 6px; }
.float-text { font-family: monospace; font-size: 15px; color: #f2ecff; }
.said { padding: 2px 8px; font-size: 12px; color: #c9b8e8; background: #17112a; } .said.bad { color: #ff9a8a; }
";

const VERBS: [(&str, &str); 16] = [
    ("panel", "spec={id, ...the panel's keys}, place (line order part, 1,2,2, or new: a line of its own), fold: a panel given whole"),
    ("catalogue", "the panels skin add can add, with what each is (doc)"),
    ("prompt", "text: put into the input line, to be finished and entered by a person"),
    ("panels", "the panels and what they hold: kind, place, fold, rect"),
    ("skin", "words, force: (skin help)"),
    ("focus", "panel"),
    ("send", "to, text, enter=true: typed into that terminal as it is"),
    ("row", "panel: the row its cursor is in (for read from)"),
    ("read", "panel: what a terminal shows now; from: the lines from that row on"),
    ("selection", "panel: the text selected in a terminal"),
    ("paste", "text, panel: pasted into a terminal, as from a clipboard (send types it)"),
    ("spawn", "panel, cmd=[...], cwd: a command in an empty terminal panel"),
    ("float", "text, title: shown whole over the window, a little larger (Esc, q or f closes it; j k scroll); no text: what floats now"),
    ("halt", "panel: what runs in a terminal ends (SIGHUP); the panel stays, and skin del closes it then"),
    ("show", "scene=<activity.json>, panel"),
    ("shot", "path: the window as a PNG"),
];

struct Scene {
    view: gtk::Box,
    picture: RefCell<Option<Picture>>,
    spec: RefCell<Spec>,
}

#[derive(Clone)]
enum Panel {
    Term(Rc<Term>),
    Scene(Rc<Scene>),
    /// folded before it was ever opened: nothing runs yet; it is made when it is unfolded
    Later(Spec, gtk::Box),
}

impl Scene {
    fn show(&self, path: &Path) -> Res<()> {
        let p = Picture::new(path)?;
        self.view.append(&p);
        if let Some(old) = self.picture.replace(Some(p)) {
            self.view.remove(&old);
        }
        let path = std::path::absolute(path).map_err(|e| e.to_string())?;
        self.spec.borrow_mut().insert("scene".into(), json!(path));
        Ok(())
    }
}

impl Panel {
    fn spec(&self) -> Spec {
        match self {
            Panel::Term(t) => t.spec.clone(),
            Panel::Scene(s) => s.spec.borrow().clone(),
            Panel::Later(s, _) => s.clone(),
        }
    }
    fn view(&self) -> gtk::Widget {
        match self {
            Panel::Term(t) => t.view.clone().upcast(),
            Panel::Scene(s) => s.view.clone().upcast(),
            Panel::Later(_, b) => b.clone().upcast(),
        }
    }
    fn info(&self) -> (&'static str, Value) {
        match self {
            Panel::Term(t) => ("term", t.info()),
            Panel::Scene(s) => ("picture", s.picture.borrow().as_ref().map_or(json!({"scene": null}), Picture::info)),
            Panel::Later(..) => ("later", json!({"pid": null})),
        }
    }
    fn end(&self) {
        if let Panel::Term(t) = self {
            t.end();
        }
    }
}

type Then = Box<dyn FnOnce(bool, Value)>;

pub struct Window {
    app_dir: PathBuf,
    config: Spec,
    place: Place,
    link: RefCell<Option<Link>>,
    waiting: RefCell<HashMap<String, Then>>,
    asked: Cell<u64>,
    win: gtk::ApplicationWindow,
    board: Board,
    said: gtk::Label,
    entry: gtk::Entry,
    over: gtk::Overlay,
    splash: RefCell<Option<gtk::Box>>,
    /// a text shown whole over the window (float), and its scroller
    floating: RefCell<Option<(gtk::Box, gtk::ScrolledWindow)>>,
    panels: RefCell<HashMap<String, Panel>>,
    boxes: RefCell<HashMap<String, (gtk::Box, gtk::Label)>>,
    here: RefCell<Option<String>>,
    /// the terminal before the one here
    was: RefCell<Option<String>>,
    lead: (gdk::Key, gdk::ModifierType),
    leading: Cell<bool>,
    past: RefCell<(Vec<String>, usize)>,
    /// an input method is composing in the line (its Up, Down, Escape are the input method's then)
    composing: Cell<bool>,
    dock: RefCell<Option<Rc<Dock>>>,
    /// what Tab completes from: the verbs the bus and the window take (asked again after each line)
    verbs: RefCell<Vec<String>>,
    /// Up and Down in the line: only the past lines that begin as the line began
    prefix: RefCell<String>,
    /// the panels' own colours (skin color, the frame ... of a panel in the settings' panels), over the window's and style.css
    colours: gtk::CssProvider,
}

/// what a panel looks like: its colours (COLOURS), and the picture under its letters (skin under): its file, and whether it is
/// a grid's cell (tzp grid make), laid again and again
type Looks = (String, [Option<gdk::RGBA>; 5], Option<(PathBuf, bool)>);

thread_local! { static WINDOW: RefCell<Option<Rc<Window>>> = const { RefCell::new(None) }; }

/// something for the window, from another thread
fn later(f: impl FnOnce(&Rc<Window>) + Send + 'static) {
    glib::MainContext::default().invoke(move || {
        if let Some(w) = WINDOW.with_borrow(Clone::clone) {
            f(&w);
        }
    });
}

fn read_json(path: &Path) -> Res<Value> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

/// what a panel is, without where and how large it is shown
fn bare(spec: &Spec) -> Spec {
    spec.iter().filter(|(k, _)| !["ratio", "fold", "doc", "under"].contains(&k.as_str()) && !COLOURS.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect()
}

/// a panel's kind in the settings' panels: its id, or its id without the number skin add gave it (shell3)
fn kind<'a>(panels: &'a Spec, ident: &str) -> Option<&'a Spec> {
    panels.get(ident).or_else(|| panels.get(ident.trim_end_matches(|c: char| c.is_ascii_digit()))).and_then(Value::as_object)
}

fn text<'a>(a: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    a.get(key).and_then(Value::as_str).filter(|s| !s.is_empty())
}

fn need<'a>(a: &'a Map<String, Value>, key: &str) -> Res<&'a str> {
    text(a, key).ok_or_else(|| format!("\"{key}\" is needed"))
}

/// what a program in a panel gets: the environment the person had, not the one the Nix package made for GTK
fn child_env(app_dir: &Path) -> Vec<(String, String)> {
    let mut env: Vec<(String, String)> = match std::env::var("TZP_ENV_BEFORE") {
        Ok(was) => String::from_utf8_lossy(&glib::base64_decode(&was)).split('\0').filter_map(|kv| kv.split_once('=')).map(|(k, v)| (k.into(), v.into())).collect(),
        _ => std::env::vars_os().filter_map(|(k, v)| Some((k.into_string().ok()?, v.into_string().ok()?))).collect(),
    };
    // the package's own, for what a panel runs
    for k in ["TZP_PATH", "TZP_BIN", "TZP_PYTHON", "TZP_EMACS_BIN", "TZP_ELIXIR"] {
        if let Some(v) = std::env::var(k).ok().filter(|v| !v.is_empty()) {
            env.retain(|(n, _)| n != k);
            env.push((k.into(), v));
        }
    }
    let get = |k: &str| env.iter().find(|(n, _)| n == k).map(|(_, v)| v.clone()).filter(|v| !v.is_empty());
    let bin = get("TZP_BIN").unwrap_or_else(|| app_dir.join("bin").display().to_string());
    let path = [Some(bin), get("PATH"), get("TZP_PATH")].into_iter().flatten().collect::<Vec<_>>().join(":");
    env.retain(|(k, _)| k != "PATH" && k != "TZP_ENV_BEFORE");
    env.push(("PATH".into(), path));
    env
}

pub fn skins_dir() -> PathBuf {
    let state = std::env::var_os("XDG_STATE_HOME").filter(|s| !s.is_empty()).map(PathBuf::from);
    state.unwrap_or_else(|| glib::home_dir().join(".local/state")).join("tezcatlipoca/skins")
}

pub struct Start {
    pub app_dir: PathBuf,
    pub skin: String,
    pub cwd: String,
    pub socket: String,
}

impl Window {
    pub fn open(app: &gtk::Application, start: &Start) -> Res<()> {
        let mut config = read_json(&start.app_dir.join("layouts/config.json"))?;
        let mine = glib::user_config_dir().join("tezcatlipoca/config.json");
        if mine.exists() {
            let Value::Object(mut doc) = read_json(&mine)? else { return Err(format!("{}: not an object", mine.display())) };
            if let Some(Value::Object(p)) = doc.shift_remove("panels") {
                config["panels"].as_object_mut().unwrap().extend(p);
            }
            config.as_object_mut().unwrap().extend(doc);
        }
        let Value::Object(config) = config else { return Err("config.json: not an object".into()) };
        let word = |k: &str| config.get(k).and_then(Value::as_str).ok_or_else(|| format!("config.json: {k} must be a text"));
        let lead = gtk::accelerator_parse(word("lead")?).ok_or_else(|| format!("config.json: no key {}", word("lead").unwrap()))?;
        let place = Place {
            cwd: start.cwd.clone(),
            session: format!("tzp-{}", std::process::id()),
            socket: start.socket.clone(),
            font: word("font")?.to_string(),
            env: child_env(&start.app_dir),
        };
        let always = word("line")? != "lead";

        let css = gtk::CssProvider::new();
        css.load_from_string(&format!("{CSS}{}", dock::CSS));
        let display = gdk::Display::default().ok_or("no display")?;
        gtk::style_context_add_provider_for_display(&display, &css, 600);
        // yours over the window's: the whole look, in GTK's CSS (.panel, .here, .name, .folded, .said, .line, .bottom, .dock ...)
        let style = glib::user_config_dir().join("tezcatlipoca/style.css");
        if style.exists() {
            let yours = gtk::CssProvider::new();
            yours.connect_parsing_error(|_, section, e| eprintln!("style.css {}: {e}", section.to_str()));
            yours.load_from_path(&style);
            gtk::style_context_add_provider_for_display(&display, &yours, 650);
        }
        let colours = gtk::CssProvider::new();
        gtk::style_context_add_provider_for_display(&display, &colours, 700);
        let win = gtk::ApplicationWindow::builder().application(app).title("tezcatlipoca").default_width(1400).default_height(900)
            .icon_name("tezcatlipoca").build(); // an icon of that name in your icon theme, if there is one
        let label = |class: &str| {
            let l = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
            l.add_css_class(class);
            l
        };
        let entry = gtk::Entry::builder().visible(always).placeholder_text("a line: skin zoom   table magit.changed-files   open README.md:3   verbs").build();
        entry.add_css_class("line");
        let over = gtk::Overlay::new();
        let w = Rc::new(Window {
            app_dir: start.app_dir.clone(), place, link: RefCell::default(), waiting: RefCell::default(), asked: Cell::new(0),
            win, board: Board::new(), said: label("said"), entry, over, splash: RefCell::default(), floating: RefCell::default(),
            panels: RefCell::default(), boxes: RefCell::default(), here: RefCell::default(), was: RefCell::default(),
            lead, leading: Cell::new(false), past: RefCell::default(), composing: Cell::new(false), config,
            dock: RefCell::default(), verbs: RefCell::default(), prefix: RefCell::default(), colours,
        });
        let first = Skin::new(&read_json(&w.skin_file(&start.skin)?)?)?;
        // one window only: the bus refuses a second, before anything starts in it
        let verbs: Map<String, Value> = VERBS.iter().map(|(k, d)| (k.to_string(), json!(d))).collect();
        let info = json!({"cwd": w.place.cwd, "session": w.place.session, "pid": std::process::id()});
        let link = Link::new(&start.socket, verbs.into(), info, |h| later(move |w| w.heard(h)))?;
        w.link.replace(Some(link));

        let d = Dock::new(w.config["lead"].as_str().unwrap_or("F12"), glib::clone!(#[weak] w, move |ch| {
            w.dock_hit(ch);
            w.led(ch);
        }));
        d.view.set_visible(w.config.get("dock") != Some(&Value::Bool(false)));
        w.dock.replace(Some(d.clone()));
        let outer = gtk::Box::new(gtk::Orientation::Vertical, 0);
        outer.append(&w.board);
        let bottom = gtk::Box::new(gtk::Orientation::Horizontal, 0);
        bottom.add_css_class("bottom");
        let line = gtk::Box::builder().orientation(gtk::Orientation::Vertical).hexpand(true).valign(gtk::Align::End).build();
        line.append(&w.said);
        line.append(&w.entry);
        bottom.append(&line);
        bottom.append(&d.view);
        outer.append(&bottom);
        w.learn();
        w.over.set_child(Some(&outer));
        w.win.set_child(Some(&w.over));
        w.entry.connect_activate(glib::clone!(#[weak] w, move |_| w.entered()));
        // the keys are taken before the line's input method sees them: while it composes (a conversion's candidates, say),
        // Up, Down and Escape are left to it
        if let Some(text) = w.entry.delegate() {
            text.connect_local("preedit-changed", false, glib::clone!(#[weak] w, #[upgrade_or] None, move |a| {
                w.composing.set(a.get(1).and_then(|v| v.get::<String>().ok()).is_some_and(|p| !p.is_empty()));
                None
            }));
        }
        let keys = gtk::EventControllerKey::builder().propagation_phase(gtk::PropagationPhase::Capture).build();
        keys.connect_key_pressed(glib::clone!(#[weak] w, #[upgrade_or] glib::Propagation::Proceed, move |_, key, _, mods| w.key(key, mods).into()));
        w.win.add_controller(keys);
        w.win.connect_close_request(glib::clone!(#[weak] w, #[upgrade_or] glib::Propagation::Proceed, move |_| {
            w.close();
            glib::Propagation::Proceed
        }));
        glib_unix::unix_signal_add_local(libc::SIGTERM, glib::clone!(#[weak] w, #[upgrade_or] glib::ControlFlow::Break, move || {
            w.win.close();
            glib::ControlFlow::Break
        }));
        w.greet();
        WINDOW.set(Some(w.clone()));
        if let Err(e) = w.change(first, false) {
            w.close();
            return Err(e);
        }
        w.win.present();
        if let Some(i) = w.first_open() {
            w.focus(&i)?;
        }
        w.say(&format!("{}, then : the line, a number or hjkl a panel, z zoom, = equal, y copy, p paste, v the clipboard", w.config["lead"].as_str().unwrap()), false);
        Ok(())
    }

    fn close(&self) {
        if let Some(l) = self.link.borrow().as_ref() {
            l.close();
        }
        self.panels.borrow().values().for_each(Panel::end);
    }
}
