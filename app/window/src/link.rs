//! The window's end of the bus (bus/, in Elixir; the messages: bus/lib/tzp_bus.ex). What others ask of the window comes as
//! calls, run on GTK's thread. If the bus ends, the window goes on, and is there again when a bus is.
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}};
use std::time::Duration;

pub enum Heard {
    Line(Value),
    Lost,
    Again,
}

pub struct Link {
    out: Arc<Mutex<Option<UnixStream>>>,
    closed: Arc<AtomicBool>,
}

type Joined = (UnixStream, BufReader<UnixStream>, Vec<Value>);

fn join(path: &str, hello: &Value) -> Result<Joined, String> {
    let mut s = UnixStream::connect(path).map_err(|e| format!("no bus at {path}: {e}"))?;
    let said = |e: std::io::Error| e.to_string();
    s.set_write_timeout(Some(Duration::from_secs(5))).map_err(said)?;
    for m in [hello, &json!({"id": "join", "verb": "subscribe", "args": {"topics": ["activity"]}})] {
        s.write_all(format!("{m}\n").as_bytes()).map_err(said)?;
    }
    let (mut lines, mut early) = (BufReader::new(s.try_clone().map_err(said)?), vec![]);
    loop {
        let mut line = String::new();
        if lines.read_line(&mut line).map_err(said)? == 0 {
            return Err("the bus ended before it answered".into());
        }
        let m: Value = serde_json::from_str(&line).map_err(|e| e.to_string())?;
        match (m["id"].as_str(), m["ok"].as_bool()) {
            (Some("provide"), Some(false)) => return Err(m["error"].as_str().unwrap_or("refused").to_string()),
            (Some("provide"), _) => {}
            (Some("join"), _) => return Ok((s, lines, early)),
            _ => early.push(m), // asked already
        }
    }
}

impl Link {
    /// verbs: what the window takes on, with a word for each; heard is called on a thread of its own
    pub fn new(path: &str, verbs: Value, info: Value, heard: impl Fn(Heard) + Send + 'static) -> Result<Link, String> {
        let hello = json!({"id": "provide", "verb": "provide", "args": {"verbs": verbs, "info": info}});
        let (s, mut lines, mut early) = join(path, &hello)?;
        let (out, closed) = (Arc::new(Mutex::new(Some(s))), Arc::new(AtomicBool::new(false)));
        let (path, out2, closed2) = (path.to_string(), out.clone(), closed.clone());
        std::thread::spawn(move || loop {
            early.drain(..).for_each(|m| heard(Heard::Line(m)));
            for line in (&mut lines).lines().map_while(Result::ok) {
                if let Ok(m) = serde_json::from_str(&line) {
                    heard(Heard::Line(m));
                }
            }
            *out2.lock().unwrap() = None;
            if closed2.load(Ordering::SeqCst) {
                return;
            }
            heard(Heard::Lost);
            loop {
                std::thread::sleep(Duration::from_secs(1));
                if closed2.load(Ordering::SeqCst) {
                    return;
                }
                if let Ok((s, l, e)) = join(&path, &hello) {
                    (lines, early) = (l, e);
                    *out2.lock().unwrap() = Some(s);
                    heard(Heard::Again);
                    break;
                }
            }
        });
        Ok(Link { out, closed })
    }

    pub fn send(&self, m: &Value) -> bool {
        let mut out = self.out.lock().unwrap();
        out.as_mut().is_some_and(|s| s.write_all(format!("{m}\n").as_bytes()).is_ok())
    }

    pub fn close(&self) {
        self.closed.store(true, Ordering::SeqCst);
        if let Some(s) = self.out.lock().unwrap().as_ref() {
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
    }
}
