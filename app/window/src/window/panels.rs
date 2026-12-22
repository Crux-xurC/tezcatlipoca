//! The panels: made from a spec, put into the board, found, focused and unfolded.
use super::*;

impl Window {
    pub(super) fn make(self: &Rc<Self>, spec: Spec) -> Res<Panel> {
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

    pub(super) fn put(self: &Rc<Self>, ident: &str, p: Panel) {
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

    pub(super) fn mark(&self, ident: &str) {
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

    pub(super) fn panel(&self, ident: &str) -> Res<Panel> {
        self.panels.borrow().get(ident).cloned().ok_or_else(|| format!("no panel {ident} ({})", self.board.with(|s| s.ids()).join(", ")))
    }

    pub(super) fn term(&self, ident: &str) -> Res<Rc<Term>> {
        match self.panel(ident)? {
            Panel::Term(t) => Ok(t),
            Panel::Later(..) => Err(format!("{ident} is folded and nothing runs in it yet (skin unfold {ident})")),
            _ => Err(format!("{ident} is a picture, not a terminal")),
        }
    }

    pub(super) fn focus(&self, ident: &str) -> Res<()> {
        self.panel(ident)?.view().grab_focus();
        Ok(())
    }

    /// there, opened first if it is folded
    pub(super) fn go_to(self: &Rc<Self>, ident: &str) -> Res<()> {
        if self.board.with(|s| s.hidden.iter().any(|p| id(p) == ident)) {
            let mut new = self.current();
            new.command(&["show", ident], self.here.borrow().as_deref(), self.config["panels"].as_object().unwrap())?;
            self.change(new, false)?;
        }
        self.unfold(ident)?;
        self.focus(ident)
    }

    /// a folded panel opened (made, if nothing ran in it yet)
    pub(super) fn unfold(self: &Rc<Self>, ident: &str) -> Res<()> {
        if self.board.with(|s| s.get(ident).is_some_and(folded)) {
            let mut new = self.current();
            new.command(&["unfold", ident], self.here.borrow().as_deref(), self.config["panels"].as_object().unwrap())?;
            self.change(new, false)?;
        }
        Ok(())
    }

    pub(super) fn first_open(&self) -> Option<String> {
        self.board.with(|s| s.panels().find(|p| !folded(p)).or_else(|| s.panels().next()).map(|p| id(p).to_string()))
    }

    pub(super) fn find(&self, path: &str) -> Res<PathBuf> {
        let path = home(path);
        let at = [self.app_dir.join(&path), Path::new(&self.place.cwd).join(&path)];
        at.into_iter().find(|p| p.exists()).ok_or_else(|| format!("no file {path}"))
    }
}
