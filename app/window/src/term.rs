//! A terminal panel: VTE, and the program in it.
use crate::skin::{Res, Spec, id};
use gtk::{gdk, gio, glib, pango};
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::os::fd::AsRawFd;
use std::os::unix::process::CommandExt;
use std::process::Command;
use vte::{Format, prelude::*};

/// what every terminal of the window shares
pub struct Place {
    pub cwd: String,
    /// the name of the Kakoune session, {session} in a command
    pub session: String,
    pub socket: String,
    pub font: String,
    /// the colour around the letters, "": none
    pub glow: String,
    pub env: Vec<(String, String)>,
}

pub struct Term {
    pub view: vte::Terminal,
    pub spec: Spec,
    pub pid: Cell<i32>,
    given: Cell<bool>,
    started: RefCell<Vec<i32>>,
}

/// lets the pty be used between fork and exec, where there is one thread only
struct Between(vte::Pty);
unsafe impl Send for Between {}
unsafe impl Sync for Between {}
impl Between {
    fn setup(&self) {
        self.0.child_setup();
    }
}

fn alive(pid: i32) -> bool {
    pid > 0 && unsafe { libc::kill(pid, 0) } == 0
}

pub fn home(path: &str) -> String {
    match path.strip_prefix("~") {
        Some(rest) if rest.is_empty() || rest.starts_with('/') => glib::home_dir().display().to_string() + rest,
        _ => path.to_string(),
    }
}

pub fn words(v: Option<&Value>) -> Option<Vec<String>> {
    v?.as_array().map(|a| a.iter().map(|w| w.as_str().map_or_else(|| w.to_string(), str::to_string)).collect())
}

/// the sixteen colours with a glow: light enough to stand on black
const SHINING: [&str; 16] = [
    "#1c1c24", "#ff6a4a", "#5ee08a", "#ffb42e", "#5aa8ff", "#d08cff", "#3fe0ff", "#e8e8f0",
    "#6a6a80", "#ff8f75", "#8cf0ac", "#ffd060", "#8cc4ff", "#e2b4ff", "#8cf0ff", "#ffffff",
];

/// White letters with a colour around them, as light spreads on a tube. VTE leaves its background out, so that the shadow is of what is
/// written and not of the whole rectangle; the panel behind it is black (.dark).
fn shine(view: &vte::Terminal, colour: &str) -> Res<()> {
    let c = gdk::RGBA::parse(colour).map_err(|_| format!("glow: no colour {colour}"))?;
    let faint = gdk::RGBA::new(c.red(), c.green(), c.blue(), c.alpha() * 0.7);
    let class = format!("glow-{}", colour.bytes().map(|b| format!("{b:02x}")).collect::<String>());
    let css = gtk::CssProvider::new();
    css.load_from_string(&format!(".{class} {{ background: none; filter: drop-shadow(0 0 2px {c}) drop-shadow(0 0 6px {faint}); }}"));
    gtk::style_context_add_provider_for_display(&view.display(), &css, 600);
    view.add_css_class(&class);
    view.set_clear_background(false);
    let palette = SHINING.map(|c| gdk::RGBA::parse(c).expect("a colour"));
    view.set_colors(Some(&gdk::RGBA::WHITE), None, &palette.each_ref());
    Ok(())
}

impl Term {
    pub fn new(place: &Place, spec: Spec) -> Res<Term> {
        let view = vte::Terminal::builder().hexpand(true).vexpand(true).scrollback_lines(10000).build();
        let font = spec.get("font").and_then(Value::as_str).unwrap_or(&place.font);
        view.set_font(Some(&pango::FontDescription::from_string(font)));
        let glow = spec.get("glow").and_then(Value::as_str).unwrap_or(&place.glow);
        if !glow.is_empty() {
            shine(&view, glow)?;
        }
        let t = Term { view, spec, pid: Cell::new(0), given: Cell::new(false), started: RefCell::default() };
        match words(t.spec.get("cmd")) {
            Some(cmd) if cmd.is_empty() => t.view.feed(b"(empty: a table or a command the bus spawns is shown here)\r\n"),
            cmd => {
                let shell = || vec![std::env::var("SHELL").unwrap_or("/bin/sh".into())];
                t.spawn(place, &cmd.unwrap_or_else(shell), t.spec.get("cwd").and_then(Value::as_str))?;
            }
        }
        Ok(t)
    }

    fn spawn(&self, place: &Place, cmd: &[String], cwd: Option<&str>) -> Res<()> {
        let cmd: Vec<String> = cmd.iter().map(|w| w.replace("{session}", &place.session)).collect();
        let pty = vte::Pty::new_sync(vte::PtyFlags::DEFAULT, gio::Cancellable::NONE).map_err(|e| e.to_string())?;
        let child = Between(pty.clone());
        let cwd = home(cwd.unwrap_or(&place.cwd));
        let mut c = Command::new(&cmd[0]);
        c.args(&cmd[1..]).current_dir(&cwd).env_clear().envs(place.env.iter().cloned());
        c.envs([("TZP_SOCKET", place.socket.as_str()), ("TZP_PANEL", id(&self.spec)), ("TERM", "xterm-256color"), ("COLORTERM", "truecolor")]);
        // the pty becomes its terminal (a session of its own, stdin, stdout, stderr)
        unsafe { c.pre_exec(move || { child.setup(); Ok(()) }) };
        self.view.set_pty(Some(&pty));
        let pid = c.spawn().map_err(|e| format!("{} (in {cwd}): {e}", cmd[0]))?.id() as i32;
        self.view.watch_child(glib::Pid(pid)); // VTE waits for its end
        self.pid.set(pid);
        self.started.borrow_mut().push(pid);
        Ok(())
    }

    /// a command in a panel the layout left empty, or in place of one given before; never over a person's shell
    pub fn give(&self, place: &Place, cmd: &[String], cwd: Option<&str>) -> Res<()> {
        if cmd.is_empty() {
            return Err(r#""cmd" is needed"#.into());
        }
        if self.pid.get() != 0 && (!self.given.get() || words(self.spec.get("cmd")) != Some(vec![])) {
            return Err(format!("{} is not an empty panel", id(&self.spec)));
        }
        self.end();
        self.pid.set(0);
        self.view.reset(true, true);
        self.given.set(true);
        self.spawn(place, cmd, cwd)
    }

    /// the program's end -> is the panel without one now (a command given in place of another: the old one's end is not the new one's)
    pub fn ended(&self, status: i32) -> bool {
        self.started.borrow_mut().retain(|p| alive(*p));
        if alive(self.pid.get()) {
            return false;
        }
        self.pid.set(0);
        let code = if libc::WIFEXITED(status) { libc::WEXITSTATUS(status) } else { -libc::WTERMSIG(status) };
        self.view.feed(format!("\r\n(ended: {code})\r\n").as_bytes());
        true
    }

    pub fn running(&self) -> Res<()> {
        if self.pid.get() == 0 { Err(format!("nothing runs in {}", id(&self.spec))) } else { Ok(()) }
    }

    pub fn row(&self) -> i64 {
        self.view.cursor_position().1
    }

    /// what is on the screen, or the lines from a row on to the cursor
    pub fn text(&self, from: Option<i64>) -> String {
        match from {
            None => self.view.text_format(Format::Text),
            Some(r) => self.view.text_range_format(Format::Text, r, 0, self.row(), self.view.column_count()).0,
        }
        .map(String::from)
        .unwrap_or_default()
    }

    pub fn info(&self) -> Value {
        let pid = Some(self.pid.get()).filter(|p| *p != 0);
        #[allow(deprecated)]
        let cwd = self.view.current_directory_uri().map(String::from);
        json!({"pid": pid, "cwd": cwd, "editor": self.spec.get("editor")})
    }

    /// what would be lost by closing it, in words
    pub fn busy(&self) -> Option<String> {
        if self.pid.get() == 0 || self.given.get() {
            return None;
        }
        match words(self.spec.get("cmd")) {
            // a table is asked again, nothing of it is lost
            Some(c) if c.len() > 1 && c[0] == "tzp" && c[1] == "table" => None,
            Some(c) if !c.is_empty() => Some(format!("{} runs in it", c[0])),
            _ => {
                let front = self.view.pty().map_or(self.pid.get(), |p| unsafe { libc::tcgetpgrp(p.fd().as_raw_fd()) });
                (front != self.pid.get()).then(|| format!("something runs in its shell (process group {front})"))
            }
        }
    }

    pub fn end(&self) {
        if self.pid.get() > 0 {
            unsafe { libc::kill(self.pid.get(), libc::SIGHUP) };
        }
    }
}
