//! A picture moved by events: an SVG drawn by librsvg, its objects changed by the rules of an activity.json (activity.rs).
//!
//! librsvg runs no script and no animation, so nothing of the picture moves by itself. The still part is drawn once into a
//! texture and again only when an object's look changes; what moves is drawn over it by GTK (a flying text, or an object
//! taken out of the still part while it pulses, blinks, travels or is turned).
use crate::activity::{Rules, paths, text};
use crate::svg::Svg;
use gtk::{cairo, gdk, gio, glib, graphene, gsk, pango, prelude::*, subclass::prelude::*};
use serde_json::{Map, Value, json};
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

/// the same text on the same way within this: one, with a count
const MERGE_MS: f64 = 150.0;

#[derive(Clone, PartialEq)]
enum Moves {
    Pulse,
    Blink,
    Travel(String),
}

#[derive(Default)]
struct Look {
    since: f64,
    fill: Option<String>,
    stroke: Option<String>,
    width: Option<f64>,
    visibility: Option<&'static str>,
    glow: Option<String>,
    deg: Option<f64>,
    moves: Option<(Moves, f64)>,
}

struct Flying {
    text: String,
    way: Vec<String>,
    stop: bool,
    since: f64,
    ms: f64,
    count: u32,
}

struct Drawn {
    size: (i32, i32),
    scale: i32,
    still: gdk::Texture,
    over: Vec<(String, gdk::Texture)>,
}

struct Scene {
    path: PathBuf,
    image: PathBuf,
    rules: Rules,
    svg: Svg,
    handle: rsvg::SvgHandle,
    view_box: cairo::Rectangle,
    curves: HashMap<String, gsk::PathMeasure>,
    looks: BTreeMap<String, Look>,
    timers: HashMap<String, glib::SourceId>,
    flying: Vec<Flying>,
    not_drawn: u64,
    events: u64,
    problems: Vec<String>,
    drawn: Option<Drawn>,
}

fn now() -> f64 {
    glib::monotonic_time() as f64 / 1000.0
}

fn load(image: &Path, svg: &Svg) -> Result<(rsvg::SvgHandle, cairo::Rectangle), String> {
    let stream = gio::MemoryInputStream::from_bytes(&glib::Bytes::from_owned(svg.text()));
    let said = |e: &dyn std::fmt::Display| format!("{}: {e}", image.display());
    let handle = rsvg::Loader::new().read_stream(&stream, Some(&gio::File::for_path(image)), gio::Cancellable::NONE).map_err(|e| said(&e))?;
    let vbox = rsvg::CairoRenderer::new(&handle).intrinsic_dimensions().vbox;
    Ok((handle, vbox.filter(|b| b.width() > 0.0 && b.height() > 0.0).ok_or_else(|| said(&"it has no viewBox"))?))
}

fn css(look: &Look) -> String {
    let mut out = String::new();
    let mut put = |k: &str, v: Option<String>| out.extend(v.map(|v| format!("{k}:{v}!important;")));
    put("fill", look.fill.clone());
    put("stroke", look.stroke.clone());
    put("stroke-width", look.width.map(|w| w.to_string()));
    put("visibility", look.visibility.map(str::to_string));
    // librsvg passes over a filter that is !important, without a word
    out.extend(look.glow.as_ref().map(|c| format!("filter:drop-shadow(0 0 4px {c}) drop-shadow(0 0 8px {c});")));
    out
}

impl Scene {
    fn new(path: &Path) -> Result<Scene, String> {
        let path = std::path::absolute(path).map_err(|e| e.to_string())?;
        let read = |p: &Path| std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
        let doc = serde_json::from_str(&read(&path)?).map_err(|e| format!("{}: {e}", path.display()))?;
        let rules = Rules::new(&doc)?;
        let image = path.parent().unwrap_or(Path::new("/")).join(&rules.image);
        let svg = Svg::new(read(&image)?).map_err(|e| format!("{}: {e}", image.display()))?;
        let (handle, view_box) = load(&image, &svg)?;
        let curve = |d: &str| gsk::Path::parse(d).ok().map(|p| gsk::PathMeasure::new(&p)).filter(|m| m.length() > 0.0);
        let curves = svg.paths.iter().filter_map(|(i, d)| Some((i.clone(), curve(d)?))).collect();
        let mut problems = rules.problems.clone();
        problems.extend(rules.ids().iter().filter(|i| !svg.has(i)).map(|i| format!("no object {i} in the picture")));
        Ok(Scene {
            path, image, rules, svg, handle, view_box, curves, problems,
            looks: BTreeMap::new(), timers: HashMap::new(), flying: vec![], not_drawn: 0, events: 0, drawn: None,
        })
    }

    fn reload(&mut self) {
        match load(&self.image, &self.svg) {
            Ok((h, b)) => (self.handle, self.view_box) = (h, b),
            Err(e) => self.problems.push(e),
        }
    }

    fn moving(&self) -> bool {
        !self.flying.is_empty() || self.looks.values().any(|l| l.moves.is_some())
    }

    /// a point of a path, t from 0 to 1, in the picture's own units
    fn at(&self, id: &str, t: f64) -> (f64, f64) {
        let Some(m) = self.curves.get(id) else { return (0.0, 0.0) };
        match m.point((m.length() as f64 * t.clamp(0.0, 1.0)) as f32) {
            Some(p) => {
                let p = p.position(&m.path());
                (p.x() as f64, p.y() as f64)
            }
            None => (0.0, 0.0),
        }
    }

    fn draw(&self, (w, h): (i32, i32), scale: i32, id: Option<&str>) -> Result<gdk::Texture, String> {
        let said = |e: &dyn std::fmt::Display| e.to_string();
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, (w * scale).max(1), (h * scale).max(1)).map_err(|e| said(&e))?;
        {
            let cr = cairo::Context::new(&surface).map_err(|e| said(&e))?;
            cr.scale(scale as f64, scale as f64);
            let (r, whole) = (rsvg::CairoRenderer::new(&self.handle), cairo::Rectangle::new(0.0, 0.0, w as f64, h as f64));
            match id {
                Some(i) => r.render_layer(&cr, Some(&format!("#{i}")), &whole),
                None => r.render_document(&cr, &whole),
            }
            .map_err(|e| said(&e))?;
        }
        let (w, h, stride) = (surface.width(), surface.height(), surface.stride());
        let bytes = glib::Bytes::from(&*surface.data().map_err(|e| said(&e))?);
        Ok(gdk::MemoryTexture::new(w, h, gdk::MemoryFormat::B8g8r8a8Premultiplied, &bytes, stride as usize).upcast())
    }

    fn prepare(&mut self, size: (i32, i32), scale: i32) -> Result<(), String> {
        if self.drawn.as_ref().is_some_and(|d| d.size == size && d.scale == scale) {
            return Ok(());
        }
        let out = |l: &Look| l.moves.is_some() || l.deg.is_some();
        let sheet = |hide: bool| -> String {
            let one = |(i, l): (&String, &Look)| format!("#{i}{{{}{}}}", css(l), if hide && out(l) { "visibility:hidden!important;" } else { "" });
            self.looks.iter().map(one).collect()
        };
        let (shown, hidden) = (sheet(false), sheet(true));
        self.handle.set_stylesheet(&shown).map_err(|e| e.to_string())?;
        let ids: Vec<String> = self.looks.iter().filter(|(_, l)| out(l)).map(|(i, _)| i.clone()).collect();
        let over = ids.into_iter().map(|i| self.draw(size, scale, Some(&i)).map(|t| (i, t))).collect::<Result<_, _>>()?;
        self.handle.set_stylesheet(&hidden).map_err(|e| e.to_string())?;
        self.drawn = Some(Drawn { size, scale, still: self.draw(size, scale, None)?, over });
        Ok(())
    }
}

fn say(w: &Picture, snap: &gtk::Snapshot, text: &str, (x, y): (f64, f64), px: f64, colour: &str) {
    let layout = w.create_pango_layout(Some(text));
    let mut font = pango::FontDescription::from_string("sans-serif");
    font.set_absolute_size(px * pango::SCALE as f64);
    layout.set_font_description(Some(&font));
    let (tw, th) = layout.pixel_size();
    snap.save();
    snap.translate(&graphene::Point::new((x - tw as f64 / 2.0) as f32, (y - th as f64 / 2.0) as f32));
    snap.append_layout(&layout, &gdk::RGBA::parse(colour).unwrap_or(gdk::RGBA::WHITE));
    snap.restore();
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Picture {
        pub(super) scene: RefCell<Option<Scene>>,
        pub(super) ticking: Cell<bool>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Picture {
        const NAME: &'static str = "TzpPicture";
        type Type = super::Picture;
        type ParentType = gtk::Widget;
    }
    impl ObjectImpl for Picture {}
    impl WidgetImpl for Picture {
        fn snapshot(&self, snap: &gtk::Snapshot) {
            let (w, h) = (self.obj().width(), self.obj().height());
            let mut scene = self.scene.borrow_mut();
            if let (Some(s), true) = (scene.as_mut(), w > 1 && h > 1)
                && let Err(e) = super::paint(&self.obj(), s, snap, w as f64, h as f64) {
                    say(&self.obj(), snap, &e, (w as f64 / 2.0, h as f64 / 2.0), 12.0, "#ff9a8a");
                }
        }
    }
}

glib::wrapper! {
    pub struct Picture(ObjectSubclass<imp::Picture>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

fn paint(widget: &Picture, s: &mut Scene, snap: &gtk::Snapshot, width: f64, height: f64) -> Result<(), String> {
    let b = s.view_box;
    let k = (width / b.width()).min(height / b.height());
    let (w, h) = ((b.width() * k).round(), (b.height() * k).round());
    s.prepare((w as i32, h as i32), widget.scale_factor())?;
    let point = |x: f64, y: f64| graphene::Point::new(x as f32, y as f32);
    snap.translate(&point((width - w) / 2.0, (height - h) / 2.0));
    let whole = graphene::Rect::new(0.0, 0.0, w as f32, h as f32);
    let drawn = s.drawn.as_ref().unwrap();
    snap.append_texture(&drawn.still, &whole);
    let now = now();
    for (i, texture) in &drawn.over {
        let Some(look) = s.looks.get(i) else { continue };
        let mut faded = false;
        snap.save();
        if let Some((moves, period)) = &look.moves {
            let t = ((now - look.since) / period).rem_euclid(1.0);
            match moves {
                Moves::Travel(path) => {
                    let (x, y) = s.at(path, t);
                    snap.translate(&point(x * k, y * k));
                }
                _ => {
                    faded = true;
                    let blink = if t < 0.5 { 1.0 } else { 0.0 };
                    snap.push_opacity(if *moves == Moves::Blink { blink } else { 1.0 - 0.7 * (1.0 - (2.0 * t - 1.0).abs()) });
                }
            }
        }
        if let Some(deg) = look.deg {
            let view = cairo::Rectangle::new(0.0, 0.0, w, h);
            if let Ok((_, r)) = rsvg::CairoRenderer::new(&s.handle).geometry_for_layer(Some(&format!("#{i}")), &view) {
                let (cx, cy) = (r.x() + r.width() / 2.0, r.y() + r.height() / 2.0);
                snap.translate(&point(cx, cy));
                snap.rotate(deg as f32);
                snap.translate(&point(-cx, -cy));
            }
        }
        snap.append_texture(texture, &whole);
        if faded {
            snap.pop();
        }
        snap.restore();
    }
    for f in &s.flying {
        let done = (now - f.since) / f.ms;
        let leg = (done as usize).min(f.way.len() - 1);
        let t = (done - leg as f64).min(1.0);
        let name = &f.way[leg];
        let (x, y) = s.at(name.trim_start_matches('-'), if name.starts_with('-') { 1.0 - t } else { t });
        let (x, y) = (x - b.x(), y - b.y());
        let ended = done >= f.way.len() as f64;
        say(widget, snap, if ended && f.stop { "✕" } else { &f.text }, (x * k, y * k), 15.0 * k, "#ff6b6b");
        if f.count > 1 {
            say(widget, snap, &format!("×{}", f.count), ((x + 13.0) * k, (y - 8.0) * k), 8.0 * k, "#ffe08a");
        }
    }
    Ok(())
}

impl Picture {
    pub fn new(path: &Path) -> Result<Picture, String> {
        let scene = Scene::new(path)?;
        let w: Picture = glib::Object::builder().property("hexpand", true).property("vexpand", true).build();
        w.imp().scene.replace(Some(scene));
        Ok(w)
    }

    pub fn info(&self) -> Value {
        let s = self.imp().scene.borrow();
        let Some(s) = s.as_ref() else { return Value::Null };
        json!({"scene": s.path, "events": s.events, "flying": s.flying.len(), "not_drawn": s.not_drawn,
               "changed": s.looks.keys().collect::<Vec<_>>(), "problems": s.problems})
    }

    pub fn event(&self, event: &Value) {
        if let Some(s) = self.imp().scene.borrow_mut().as_mut() {
            s.events += 1;
            for e in s.rules.effects(event) {
                self.apply(s, &e);
            }
        }
        self.wake();
    }

    fn apply(&self, s: &mut Scene, e: &Map<String, Value>) {
        let (kind, way) = (text(e, "type").unwrap_or_default(), paths(e));
        if way.iter().any(|p| !s.curves.contains_key(p.trim_start_matches('-'))) {
            return;
        }
        let n = |k: &str| e.get(k).and_then(Value::as_f64);
        if kind == "fly" {
            return fly(s, text(e, "text").unwrap_or_default(), way, e.get("stop") == Some(&Value::Bool(true)), n("period_ms").unwrap_or(1200.0));
        }
        let Some(id) = text(e, "target").filter(|i| s.svg.has(i)) else { return };
        if let Some(t) = s.timers.remove(&id) {
            t.remove();
        }
        s.drawn = None;
        if kind == "reset" {
            return reset(s, &id);
        }
        let look = s.looks.entry(id.clone()).or_insert_with(|| Look { since: now(), ..Default::default() });
        let mut moves = |m: Moves, ms: f64| look.moves = Some((m, n("period_ms").unwrap_or(ms)));
        match kind.as_str() {
            "pulse" => moves(Moves::Pulse, 1000.0),
            "blink" => moves(Moves::Blink, 500.0),
            "travel" => moves(Moves::Travel(way[0].trim_start_matches('-').to_string()), 2000.0),
            "color" => look.fill = text(e, "value"),
            "stroke" => {
                look.stroke = text(e, "value");
                look.width = n("width").filter(|w| *w != 0.0).or(look.width);
            }
            "glow" => look.glow = Some(text(e, "color").unwrap_or("#0cf".into())),
            "show" => look.visibility = Some("visible"),
            "hide" => look.visibility = Some("hidden"),
            "rotate" => look.deg = Some(n("deg").unwrap_or(0.0)),
            _ => {}
        }
        if look.moves.is_some() && ["pulse", "blink", "travel"].contains(&kind.as_str()) {
            look.fill = text(e, "color").or(look.fill.take());
        }
        if kind == "text" {
            s.svg.texts.insert(id.clone(), text(e, "value").unwrap_or_default());
            s.reload();
        }
        if let Some(ms) = n("for_ms") {
            let (weak, i) = (self.downgrade(), id.clone());
            let expire = move || {
                let Some(w) = weak.upgrade() else { return };
                if let Some(s) = w.imp().scene.borrow_mut().as_mut() {
                    s.timers.remove(&i);
                    s.drawn = None;
                    reset(s, &i);
                }
                w.wake();
            };
            s.timers.insert(id, glib::timeout_add_local_once(std::time::Duration::from_millis(ms.max(0.0) as u64), expire));
        }
    }

    /// drawn again each frame only while something moves
    fn wake(&self) {
        self.queue_draw();
        let moving = |w: &Picture| w.imp().scene.borrow().as_ref().is_some_and(Scene::moving);
        if self.imp().ticking.get() || !moving(self) {
            return;
        }
        self.imp().ticking.set(true);
        self.add_tick_callback(move |w, _| {
            if let Some(s) = w.imp().scene.borrow_mut().as_mut() {
                let now = now();
                s.flying.retain(|f| now - f.since < f.ms * f.way.len() as f64 + if f.stop { 600.0 } else { 0.0 });
            }
            w.queue_draw();
            let go_on = moving(w);
            w.imp().ticking.set(go_on);
            if go_on { glib::ControlFlow::Continue } else { glib::ControlFlow::Break }
        });
    }
}

fn reset(s: &mut Scene, id: &str) {
    s.looks.remove(id);
    if s.svg.texts.remove(id).is_some() {
        s.reload();
    }
}

fn fly(s: &mut Scene, text: String, way: Vec<String>, stop: bool, ms: f64) {
    let now = now();
    if let Some(f) = s.flying.iter_mut().find(|f| f.text == text && f.way == way && f.stop == stop && now - f.since < MERGE_MS) {
        f.count += 1;
    } else if s.flying.len() >= s.rules.max_flying {
        s.not_drawn += 1;
    } else {
        s.flying.push(Flying { text, way, stop, since: now, ms, count: 1 });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// what librsvg draws with a look: a rule it does not take is passed over, so only the pixels tell
    fn drawn(look: &Look) -> Vec<u8> {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 60 60"><g id="a"><rect x="20" y="20" width="20" height="20" fill="gray" stroke="black"/></g></svg>"#;
        let (mut handle, _) = load(Path::new("a.svg"), &Svg::new(svg.into()).unwrap()).unwrap();
        handle.set_stylesheet(&format!("#a{{{0}}}#a rect{{{0}}}", css(look))).unwrap();
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 60, 60).unwrap();
        let whole = cairo::Rectangle::new(0.0, 0.0, 60.0, 60.0);
        rsvg::CairoRenderer::new(&handle).render_document(&cairo::Context::new(&surface).unwrap(), &whole).unwrap();
        surface.data().unwrap().to_vec()
    }

    #[test]
    fn every_look_is_drawn() {
        let plain = drawn(&Look::default());
        let red = || Some("#f00".to_string());
        for (name, look) in [
            ("fill", Look { fill: red(), ..Default::default() }),
            ("stroke", Look { stroke: red(), ..Default::default() }),
            ("width", Look { width: Some(6.0), ..Default::default() }),
            ("hidden", Look { visibility: Some("hidden"), ..Default::default() }),
            ("glow", Look { glow: red(), ..Default::default() }),
            ("glow with fill", Look { glow: red(), fill: Some("gray".into()), ..Default::default() }),
        ] {
            assert!(drawn(&look) != plain, "{name} changes nothing");
        }
    }
}
