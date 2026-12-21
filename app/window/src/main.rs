//! tezcatlipoca's window. Started by `tzp window`, which sees to the bus first:
//! tzp-window --skin NAME|FILE --cwd DIR   (TZP_APP: where layouts/ and scenes/ are; TZP_SOCKET: the bus)
mod activity;
mod board;
mod dock;
mod link;
mod picture;
mod skin;
mod svg;
mod term;
mod window;

use gtk::{gio, glib, prelude::*};
use std::cell::RefCell;
use std::process::ExitCode;
use std::rc::Rc;

fn start() -> Result<window::Start, String> {
    let env = |k: &str| std::env::var(k).map_err(|_| format!("{k} is not set: start it with tzp window"));
    let (mut skin, mut cwd, mut args) = ("default".to_string(), ".".to_string(), std::env::args().skip(1));
    while let Some(a) = args.next() {
        let v = args.next().ok_or_else(|| format!("{a} needs a value"))?;
        match a.as_str() {
            "--skin" => skin = v,
            "--cwd" => cwd = v,
            _ => return Err(format!("no option {a} (--skin, --cwd)")),
        }
    }
    let cwd = std::fs::canonicalize(&cwd).map_err(|e| format!("{cwd}: {e}"))?.display().to_string();
    Ok(window::Start { app_dir: env("TZP_APP")?.into(), socket: env("TZP_SOCKET")?, skin, cwd })
}

fn main() -> ExitCode {
    glib::set_prgname(Some("tezcatlipoca")); // the window's class
    let start = match start() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("! {e}");
            return ExitCode::FAILURE;
        }
    };
    let app = gtk::Application::builder().application_id("io.github.crux_xurc.tezcatlipoca").flags(gio::ApplicationFlags::NON_UNIQUE).build();
    let failed = Rc::new(RefCell::new(None));
    app.connect_activate(glib::clone!(#[strong] failed, move |app| {
        if let Err(e) = window::Window::open(app, &start) {
            failed.replace(Some(e));
            app.quit();
        }
    }));
    app.run_with_args::<&str>(&[]);
    match failed.take() {
        None => ExitCode::SUCCESS,
        Some(e) => {
            eprintln!("! {e}");
            ExitCode::FAILURE
        }
    }
}
