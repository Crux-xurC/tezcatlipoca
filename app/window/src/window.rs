//! The window: the panels (terminals and pictures) as the skin says, the input line and the keys. It takes its verbs on at
//! the bus, which brings it what others ask; what needs no window is the bus's (bus/lib/verbs.ex).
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

/// the words after skin
const SKIN_WORDS: [&str; 29] = [
    "primary", "secondary", "tertiary", "main", "sub", "tert", "axis", "equal", "zoom", "unzoom", "add", "del", "switch", "focus",
    "fold", "unfold", "name", "save", "read", "list", "window", "dock", "help", "line", "color", "move", "hide", "show", "under",
];

/// what a panel looks like: its colours (COLOURS), and the picture under its letters (skin under): its file, and whether it is
/// a grid's cell (tzp grid make), laid again and again
type Looks = (String, [Option<gdk::RGBA>; 5], Option<(PathBuf, bool)>);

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

    /// the picture of the start, over the window; it takes no input, and goes by itself or with the first key
    fn greet(self: &Rc<Self>) {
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

    fn ungreet(&self) {
        if let Some(b) = self.splash.take() {
            self.over.remove_overlay(&b);
        }
    }

    // -- the bus ----------------------------------------------------------------------------
    fn heard(self: &Rc<Self>, h: Heard) {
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

    fn send(&self, m: &Value) -> bool {
        self.link.borrow().as_ref().is_some_and(|l| l.send(m))
    }

    fn ask(&self, verb: &str, args: Value, then: Then) {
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

    fn verb(self: &Rc<Self>, verb: &str, a: &Map<String, Value>) -> Res<Value> {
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

    fn said_panels(&self) -> Value {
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

    // -- the skin -------------------------------------------------------------------------
    /// a saved skin's name (yours first, then the ones shipped), or a path to a file
    fn skin_file(&self, name: &str) -> Res<PathBuf> {
        if !good(name) {
            return Ok(std::path::absolute(home(name)).unwrap_or_else(|_| name.into()));
        }
        let at = [skins_dir(), self.app_dir.join("layouts")].map(|d| d.join(format!("{name}.json")));
        at.into_iter().find(|p| name != "config" && p.exists()).ok_or_else(|| format!("no skin {name} ({})", self.skins().join(", ")))
    }

    fn skins(&self) -> Vec<String> {
        let mut out: Vec<String> = [skins_dir(), self.app_dir.join("layouts")].iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten().flatten()
            .filter_map(|f| f.file_name().to_str()?.strip_suffix(".json").map(str::to_string)).filter(|n| n != "config" && !n.starts_with('.')).collect();
        out.sort();
        out.dedup();
        out
    }

    /// the skin with what its panels hold now (a picture shown since)
    fn current(&self) -> Skin {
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

    fn skin(self: &Rc<Self>, words: &[&str], force: bool) -> Res<Value> {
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

    fn save(&self, name: &str) -> Res<Value> {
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

    fn size(&self, a: &[&str]) -> Res<()> {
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
    fn change(self: &Rc<Self>, skin: Skin, force: bool) -> Res<()> {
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
    fn looks(&self, skin: &Skin) -> Res<Vec<Looks>> {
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
    fn paint(&self, looks: &[Looks]) {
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

    fn make(self: &Rc<Self>, spec: Spec) -> Res<Panel> {
        if let Some(scene) = spec.get("scene") {
            let view = gtk::Box::builder().focusable(true).build();
            view.add_css_class("picture");
            let path = scene.as_str().filter(|s| !s.is_empty()).map(|s| self.find(s)).transpose()?;
            let s = Scene { view, picture: RefCell::default(), spec: RefCell::new(spec) };
            path.map(|p| s.show(&p)).transpose()?;
            return Ok(Panel::Scene(Rc::new(s)));
        }
        let t = Rc::new(Term::new(&self.place, spec)?);
        t.view.connect_child_exited(glib::clone!(#[weak(rename_to = w)] self, #[weak] t, move |_, status| {
            if t.ended(status) {
                w.ask("publish", json!({"topic": "panel", "data": {"id": id(&t.spec), "ended": status}}), Box::new(|_, _| ()));
            }
        }));
        Ok(Panel::Term(t))
    }

    fn put(self: &Rc<Self>, ident: &str, p: Panel) {
        let b = gtk::Box::builder().orientation(gtk::Orientation::Vertical).overflow(gtk::Overflow::Hidden).build();
        b.add_css_class("panel");
        if matches!(p, Panel::Term(_)) {
            b.add_css_class("dark");
        }
        let name = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
        name.add_css_class("name");
        let click = gtk::GestureClick::new();
        let i = ident.to_string();
        click.connect_released(glib::clone!(#[weak(rename_to = w)] self, move |_, _, _, _| {
            if let Err(e) = w.go_to(&i) {
                w.say(&e, true);
            }
        }));
        name.add_controller(click);
        b.append(&name);
        b.append(&p.view());
        let f = gtk::EventControllerFocus::new();
        let i = ident.to_string();
        f.connect_enter(glib::clone!(#[weak(rename_to = w)] self, move |_| w.mark(&i)));
        p.view().add_controller(f);
        self.board.add(ident, &b);
        self.boxes.borrow_mut().insert(ident.to_string(), (b, name));
        self.panels.borrow_mut().insert(ident.to_string(), p);
    }

    fn mark(&self, ident: &str) {
        let boxes = self.boxes.borrow();
        let Some((b, _)) = boxes.get(ident) else { return };
        if let Some(before) = self.here.replace(Some(ident.to_string()))
            && let Some((old, _)) = boxes.get(&before) {
                old.remove_css_class("here");
                if before != ident && matches!(self.panels.borrow().get(&before), Some(Panel::Term(_))) {
                    self.was.replace(Some(before));
                }
            }
        b.add_css_class("here");
    }

    fn panel(&self, ident: &str) -> Res<Panel> {
        self.panels.borrow().get(ident).cloned().ok_or_else(|| format!("no panel {ident} ({})", self.board.with(|s| s.ids()).join(", ")))
    }

    fn term(&self, ident: &str) -> Res<Rc<Term>> {
        match self.panel(ident)? {
            Panel::Term(t) => Ok(t),
            Panel::Later(..) => Err(format!("{ident} is folded and nothing runs in it yet (skin unfold {ident})")),
            _ => Err(format!("{ident} is a picture, not a terminal")),
        }
    }

    fn focus(&self, ident: &str) -> Res<()> {
        self.panel(ident)?.view().grab_focus();
        Ok(())
    }

    /// there, opened first if it is folded
    fn go_to(self: &Rc<Self>, ident: &str) -> Res<()> {
        if self.board.with(|s| s.hidden.iter().any(|p| id(p) == ident)) {
            let mut new = self.current();
            new.command(&["show", ident], self.here.borrow().as_deref(), self.config["panels"].as_object().unwrap())?;
            self.change(new, false)?;
        }
        self.unfold(ident)?;
        self.focus(ident)
    }

    /// a folded panel opened (made, if nothing ran in it yet)
    fn unfold(self: &Rc<Self>, ident: &str) -> Res<()> {
        if self.board.with(|s| s.get(ident).is_some_and(folded)) {
            let mut new = self.current();
            new.command(&["unfold", ident], self.here.borrow().as_deref(), self.config["panels"].as_object().unwrap())?;
            self.change(new, false)?;
        }
        Ok(())
    }

    fn first_open(&self) -> Option<String> {
        self.board.with(|s| s.panels().find(|p| !folded(p)).or_else(|| s.panels().next()).map(|p| id(p).to_string()))
    }

    fn find(&self, path: &str) -> Res<PathBuf> {
        let path = home(path);
        let at = [self.app_dir.join(&path), Path::new(&self.place.cwd).join(&path)];
        at.into_iter().find(|p| p.exists()).ok_or_else(|| format!("no file {path}"))
    }

    // -- keys and the line --------------------------------------------------------------
    /// -> is the key the window's
    fn key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> bool {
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
    fn led(self: &Rc<Self>, ch: char) {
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

    fn leave(&self) {
        self.entry.set_visible(self.config["line"] != "lead");
        let here = self.here.borrow().clone();
        let _ = here.map(|i| self.focus(&i));
    }

    fn entered(self: &Rc<Self>) {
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

    fn dock_hit(&self, ch: char) {
        if let Some(d) = self.dock.borrow().as_ref() {
            d.leading(false);
            d.hit(ch);
        }
    }

    /// the verbs, from the bus (what it and the window take now)
    fn learn(self: &Rc<Self>) {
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
    fn complete(&self) {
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

    fn tell(&self, ok: bool, v: Value) {
        let text = match v {
            Value::Null => "ok".to_string(),
            Value::String(s) => s,
            v => v.to_string(),
        };
        self.say(&text, !ok);
    }

    fn say(&self, text: &str, bad: bool) {
        self.said.set_text(&text.replace('\n', "  "));
        if bad { self.said.add_css_class("bad") } else { self.said.remove_css_class("bad") }
    }

    // -- copying: the text goes to a command and comes from one (config.json copy, paste), not kept here -------
    /// the terminal named, else the one here; asked from the one here itself, the one before it
    fn chosen(&self, a: &Map<String, Value>) -> Res<Rc<Term>> {
        let here = self.here.borrow().clone();
        let other = if here.as_deref().is_some() && here.as_deref() == text(a, "from") { self.was.borrow().clone() } else { here };
        self.term(text(a, "panel").map(str::to_string).or(other).as_deref().unwrap_or(""))
    }

    fn selection(&self, a: &Map<String, Value>) -> Res<String> {
        let t = self.chosen(a)?;
        let got = t.view.has_selection().then(|| t.view.text_selected(vte::Format::Text)).flatten().filter(|s| !s.is_empty());
        got.map(String::from).ok_or_else(|| format!("nothing is selected in {}", id(&t.spec)))
    }

    fn paste(&self, a: &Map<String, Value>, what: &str) -> Res<()> {
        let t = self.chosen(a)?;
        t.running()?;
        t.view.paste_text(what);
        self.focus(id(&t.spec))
    }

    /// a command of the settings, beside the window; then its answer
    fn through(&self, key: &str, input: String, then: impl FnOnce(&Rc<Window>, String) + Send + 'static) {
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
    fn float(&self, title: &str, text: &str) {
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

    fn unfloat(&self) {
        if let Some((b, _)) = self.floating.take() {
            self.over.remove_overlay(&b);
            let here = self.here.borrow().clone(); // not borrowed past here: focus marks it
            if let Some(i) = here {
                let _ = self.focus(&i);
            }
        }
    }

    fn copy(&self) {
        match self.selection(&Map::new()) {
            Err(e) => self.say(&e, true),
            Ok(text) => {
                self.win.clipboard().set_text(&text);
                let n = text.chars().count();
                self.through("copy", text, move |w, _| w.say(&format!("copied: {n} letters"), false));
            }
        }
    }

    fn paste_newest(&self) {
        let at: Map<String, Value> = self.here.borrow().iter().map(|i| ("panel".to_string(), json!(i))).collect();
        self.through("paste", String::new(), move |w, text| {
            if let Err(e) = w.paste(&at, &text) {
                w.say(&e, true);
            }
        });
    }

    fn shot(&self, path: &str) -> Res<Value> {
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

fn good(name: &str) -> bool {
    Regex::new("^[A-Za-z0-9][A-Za-z0-9_-]{0,63}$").unwrap().is_match(name)
}
