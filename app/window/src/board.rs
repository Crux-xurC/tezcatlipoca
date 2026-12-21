//! The panels, each where the skin says; a panel that moves or changes its size goes on running.
use crate::skin::{Border, Skin};
use gtk::{gdk, glib, prelude::*, subclass::prelude::*};
use std::cell::RefCell;

struct Taken {
    border: Border,
    /// moved along x
    across: bool,
    /// of what it divides: the window, or a line for parts
    size: i64,
    start: Vec<i64>,
}

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Board {
        pub(super) skin: RefCell<Option<Skin>>,
        pub(super) boxes: RefCell<Vec<(String, gtk::Widget)>>,
        pub(super) taken: RefCell<Option<Taken>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Board {
        const NAME: &'static str = "TzpBoard";
        type Type = super::Board;
        type ParentType = gtk::Widget;
    }
    impl ObjectImpl for Board {
        fn dispose(&self) {
            self.boxes.borrow_mut().drain(..).for_each(|(_, b)| b.unparent());
        }
    }
    impl WidgetImpl for Board {
        fn measure(&self, _: gtk::Orientation, _: i32) -> (i32, i32, i32, i32) {
            (0, 0, -1, -1)
        }
        fn size_allocate(&self, w: i32, h: i32, _: i32) {
            let rects = self.skin.borrow().as_ref().map(|s| s.rects(w as i64, h as i64)).unwrap_or_default();
            for (id, b) in self.boxes.borrow().iter() {
                let Some((_, [x, y, w, h])) = rects.iter().find(|(i, _)| i == id) else { continue };
                // GTK refuses less than a widget's own least size; what is over is cut off
                let w = (*w as i32).max(b.measure(gtk::Orientation::Horizontal, -1).0);
                let h = (*h as i32).max(b.measure(gtk::Orientation::Vertical, -1).0);
                b.size_allocate(&gdk::Rectangle::new(*x as i32, *y as i32, w, h), -1);
            }
        }
    }
}

glib::wrapper! {
    pub struct Board(ObjectSubclass<imp::Board>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Board {
    pub fn new() -> Board {
        let b: Board = glib::Object::builder().property("hexpand", true).property("vexpand", true).property("overflow", gtk::Overflow::Hidden).build();
        let drag = gtk::GestureDrag::builder().propagation_phase(gtk::PropagationPhase::Capture).build();
        drag.connect_drag_begin(glib::clone!(#[weak] b, move |g, x, y| {
            let taken = b.border(x, y).map(|(border, across, size)| {
                let start = b.with(|s| s.beside(border));
                Taken { border, across, size, start }
            });
            g.set_state(if taken.is_some() { gtk::EventSequenceState::Claimed } else { gtk::EventSequenceState::Denied });
            b.imp().taken.replace(taken);
        }));
        drag.connect_drag_update(glib::clone!(#[weak] b, move |_, dx, dy| {
            if let Some(t) = b.imp().taken.borrow().as_ref() {
                let by = if t.across { dx } else { dy }.round() as i64;
                // the skin may have changed under the mouse
                b.with(|s| if s.beside_is(t.border, t.start.len()) { s.drag(t.border, &t.start, by, t.size) });
                b.queue_allocate();
            }
        }));
        b.add_controller(drag);
        let motion = gtk::EventControllerMotion::new();
        motion.connect_motion(glib::clone!(#[weak] b, move |_, x, y| {
            b.set_cursor_from_name(b.border(x, y).map(|(_, across, _)| if across { "col-resize" } else { "row-resize" }));
        }));
        b.add_controller(motion);
        b
    }

    /// the border at a point, whether it moves along x, and the size of what it divides
    fn border(&self, x: f64, y: f64) -> Option<(Border, bool, i64)> {
        let (w, h) = (self.width() as i64, self.height() as i64);
        self.with(|s| s.border(x, y, w, h))
    }

    /// the skin shown now
    pub fn with<T>(&self, f: impl FnOnce(&mut Skin) -> T) -> T {
        f(self.imp().skin.borrow_mut().get_or_insert_with(Skin::empty))
    }

    pub fn add(&self, id: &str, b: &impl IsA<gtk::Widget>) {
        b.set_parent(self);
        self.imp().boxes.borrow_mut().push((id.to_string(), b.clone().upcast()));
    }

    pub fn remove(&self, id: &str) {
        let at = self.imp().boxes.borrow().iter().position(|(i, _)| i == id);
        if let Some(at) = at {
            let (_, b) = self.imp().boxes.borrow_mut().remove(at);
            b.unparent();
        }
    }
}
