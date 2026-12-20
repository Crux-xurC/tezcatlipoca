"""The window: a layout (JSON) of panels -- terminals (VTE) and pictures -- and the bus they are reached by."""
import base64
import collections
import json
import os
import re
import shlex
import subprocess
import tempfile
import threading
import time

import gi
gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Graphene", "1.0")
gi.require_version("Vte", "3.91")
from gi.repository import Gdk, Gio, GLib, Graphene, Gtk, Pango, Vte

from . import book, intents, lines
from .bus import Bus, BusError, Later, LIMIT, listen, need, socket_path
from .picture import Picture
from .skin import HELP, Skin
from .xipe import Xipe

APP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CSS = b"""
.panel { border: 1px solid #39324f; } .panel.here { border-color: #b99cff; }
.picture { background: #120a26; }
.splash { background: radial-gradient(ellipse at center, #e6dff5 0%, #a799d0 45%, #120a26 100%); }
.name { padding: 0 6px; font-size: 11px; color: #b3a6d9; background: #17112a; } .here > .name { color: #fff; }
.line { border-radius: 0; min-height: 26px; }
.said { padding: 2px 8px; font-size: 12px; color: #c9b8e8; background: #17112a; } .said.bad { color: #ff9a8a; }
"""


class Term:
    kind = "term"

    def __init__(self, win, spec):
        self.win, self.spec, self.pid, self.given = win, spec, None, False
        self.view = Vte.Terminal(hexpand=True, vexpand=True, scrollback_lines=10000)
        self.view.set_font(Pango.FontDescription(spec.get("font") or win.font))
        self.view.connect("child-exited", self.exited)
        if spec.get("cmd") != []:
            self.spawn(spec.get("cmd") or [os.environ.get("SHELL", "/bin/sh")], spec.get("cwd"))
        else:
            self.view.feed(b"(empty: a table or a command the bus spawns is shown here)\r\n")

    def spawn(self, cmd, cwd=None):
        env = child_env()
        env.update(TZP_SOCKET=self.win.socket, TZP_PANEL=self.spec["id"], TERM="xterm-256color")
        cmd = [c.replace("{session}", self.win.session) for c in cmd]
        ok, pid = self.view.spawn_sync(Vte.PtyFlags.DEFAULT, os.path.expanduser(cwd or self.win.cwd), cmd,
                                       ["%s=%s" % kv for kv in env.items()],
                                       # VTE would add the window's own environment to env
                                       GLib.SpawnFlags.SEARCH_PATH_FROM_ENVP | Vte.SPAWN_NO_PARENT_ENVV, None, None, None)
        self.pid = pid

    def give(self, cmd, cwd):
        """a command in a panel the layout left empty, or in place of one given before; never over a person's shell"""
        if self.pid and not self.given:
            raise BusError("%s is not an empty panel" % self.spec["id"])
        if self.pid:
            os.kill(self.pid, 1)
        self.view.reset(True, True)
        self.given = True
        self.spawn(cmd, cwd)

    def exited(self, _view, status):
        # a command given in place of another: the old one's end is not the new one's
        if self.pid and alive(self.pid):
            return
        self.pid = None
        self.view.feed(b"\r\n(ended: %d)\r\n" % os.waitstatus_to_exitcode(status))
        self.win.bus.publish("panel", {"id": self.spec["id"], "ended": status})

    def send(self, text):
        if not self.pid:
            raise BusError("nothing runs in %s" % self.spec["id"])
        self.view.feed_child(text.encode())

    def row(self):
        return self.view.get_cursor_position()[1]

    def text(self, start=None):
        """what is on the screen, or the lines from a row on to the cursor"""
        if start is None:
            return self.view.get_text_format(Vte.Format.TEXT) or ""
        return self.view.get_text_range_format(Vte.Format.TEXT, start, 0, self.row(), self.view.get_column_count())[0] or ""

    def info(self):
        return {"pid": self.pid, "cwd": self.view.get_current_directory_uri()}


    def busy(self):
        """what would be lost by closing it -> its words | None"""
        if not self.pid or self.given:
            return None
        if (self.spec.get("cmd") or [])[:2] == ["tzp", "table"]:
            return None             # a table is asked again, nothing of it is lost
        if self.spec.get("cmd"):
            return "%s runs in it" % self.spec["cmd"][0]
        pty = self.view.get_pty()
        front = os.tcgetpgrp(pty.get_fd()) if pty else self.pid
        return "something runs in its shell (process group %d)" % front if front != self.pid else None

    def end(self):
        if self.pid:
            try:
                os.kill(self.pid, 1)
            except ProcessLookupError:
                pass


def child_env():
    """what a program in a panel gets: the environment the person had, not the one the Nix package made for GTK"""
    env = dict(os.environ)
    if env.get("TZP_ENV_BEFORE"):
        was = base64.b64decode(env["TZP_ENV_BEFORE"]).decode("utf-8", "surrogateescape")
        env = dict(kv.split("=", 1) for kv in was.split("\0") if "=" in kv)
    for k in ("TZP_PATH", "TZP_BIN", "TZP_PYTHON", "TZP_EMACS_BIN"):
        if os.environ.get(k):
            env[k] = os.environ[k]
    env["PATH"] = ":".join(p for p in (env.get("TZP_BIN") or os.path.join(APP, "bin"), env.get("PATH"), env.get("TZP_PATH")) if p)
    return env


def alive(pid):
    try:
        os.kill(pid, 0)
        return True
    except ProcessLookupError:
        return False


class Scene:
    kind = "picture"

    def __init__(self, win, spec):
        self.view = Gtk.Box(focusable=True)
        self.view.add_css_class("picture")
        self.spec, self.picture = spec, None
        if spec.get("scene"):
            self.show(win.find(spec["scene"]))

    def show(self, path):
        p = Picture(path)
        if self.picture:
            self.view.remove(self.picture)
        self.picture = p
        self.view.append(p)
        self.spec["scene"] = os.path.abspath(path)

    def busy(self):
        return None

    def end(self):
        pass

    def info(self):
        return self.picture.info() if self.picture else {"scene": None}


class Board(Gtk.Widget):
    """the panels, each where the skin says; a panel that moves or changes its size goes on running"""

    def __init__(self, win):
        super().__init__(hexpand=True, vexpand=True, overflow=Gtk.Overflow.HIDDEN)
        self.win, self.taken = win, None
        drag = Gtk.GestureDrag(propagation_phase=Gtk.PropagationPhase.CAPTURE)
        drag.connect("drag-begin", self.begin)
        drag.connect("drag-update", self.update)
        self.add_controller(drag)
        move = Gtk.EventControllerMotion()
        move.connect("motion", self.motion)
        self.add_controller(move)

    def do_measure(self, _orientation, _for):
        return 0, 0, -1, -1

    def do_size_allocate(self, w, h, _baseline):
        rects = self.win.skin.rects(w, h)
        for i, box in self.win.boxes.items():
            x, y, bw, bh = rects[i]
            # GTK refuses less than a widget's own least size; what is over is cut off
            least_w = box.measure(Gtk.Orientation.HORIZONTAL, -1)[0]
            least_h = box.measure(Gtk.Orientation.VERTICAL, -1)[0]
            r = Gdk.Rectangle()
            r.x, r.y, r.width, r.height = x, y, max(bw, least_w), max(bh, least_h)
            box.size_allocate(r, -1)

    def motion(self, _c, x, y):
        b = self.win.skin.border(x, y, self.get_width(), self.get_height())
        across = b and (b[0] is None) == (self.win.skin.axis == "h")
        self.set_cursor_from_name(None if b is None else "col-resize" if across else "row-resize")

    def begin(self, g, x, y):
        skin, w, h = self.win.skin, self.get_width(), self.get_height()
        b = skin.border(x, y, w, h)
        self.taken = None
        if b is None:
            return g.set_state(Gtk.EventSequenceState.DENIED)
        g.set_state(Gtk.EventSequenceState.CLAIMED)
        along = (b[0] is None) == (skin.axis == "h")
        self.taken = b, along, w if along else h, list(skin.ratio if b[0] is None else [p["ratio"] for p in skin.columns[b[0]]])

    def update(self, _g, dx, dy):
        if self.taken:
            b, along, size, start = self.taken
            self.win.skin.drag(b, start, round(dx if along else dy), size)
            self.queue_allocate()


class Client:
    """one connection; what it is sent waits in a queue of its own, so a slow reader holds nobody"""

    def __init__(self, win, conn):
        self.win, self.conn, self.queue, self.closed = win, conn, collections.deque(), False
        self.more = threading.Event()
        threading.Thread(target=self.read, daemon=True).start()
        threading.Thread(target=self.write, daemon=True).start()

    def read(self):
        try:
            with self.conn.makefile("rb") as f:
                while True:
                    line = f.readline(LIMIT)
                    if not line.endswith(b"\n"):
                        break
                    GLib.idle_add(self.heard, line.decode("utf-8", "replace"))
        except OSError:
            pass
        GLib.idle_add(self.end)

    def heard(self, line):
        self.win.bus.dispatch(line, self)
        return False

    def send(self, msg):
        if len(self.queue) > 10000:
            return self.end()
        self.queue.append((json.dumps(msg, ensure_ascii=False) + "\n").encode())
        self.more.set()

    def write(self):
        while not self.closed:
            self.more.wait()
            self.more.clear()
            try:
                while self.queue:
                    self.conn.sendall(self.queue.popleft())
            except OSError:
                return

    def end(self):
        self.closed = True
        self.more.set()
        self.win.bus.drop(self)
        self.conn.close()
        return False


class Window:
    def __init__(self, app, skin, cwd):
        self.cwd, self.session, self.socket = cwd, "tzp-%d" % os.getpid(), socket_path()
        self.config = settings()
        self.font = self.config["font"]
        self.panels, self.boxes, self.names, self.here, self.running = {}, {}, {}, None, None
        self.was = None             # the terminal before the one here
        self.skin = Skin({"columns": [[]]})
        first = Skin(read_json(skin_file(skin)))
        self.bus = Bus()
        self.listener = listen(self.socket)
        self.verbs()

        css = Gtk.CssProvider()
        css.load_from_data(CSS)
        Gtk.StyleContext.add_provider_for_display(Gdk.Display.get_default(), css, 600)
        self.win = Gtk.ApplicationWindow(application=app, title="tezcatlipoca", default_width=1400, default_height=900)
        self.win.set_icon_name("tezcatlipoca")      # an icon of that name in your icon theme, if there is one
        outer = Gtk.Box(orientation=Gtk.Orientation.VERTICAL)
        self.board = Board(self)
        self.said = Gtk.Label(xalign=0, ellipsize=Pango.EllipsizeMode.END)
        self.said.add_css_class("said")
        self.always = self.config["line"] != "lead"
        self.entry = Gtk.Entry(placeholder_text="a line: skin zoom   table magit.changed-files   open README.md:3   verbs", visible=self.always)
        self.entry.add_css_class("line")
        self.entry.connect("activate", self.entered)
        self.past, self.at = [], 0
        for w in (self.board, self.said, self.entry):
            outer.append(w)
        self.over = Gtk.Overlay(child=outer)
        self.win.set_child(self.over)
        self.splash = None
        self.greet()
        keys = Gtk.EventControllerKey(propagation_phase=Gtk.PropagationPhase.CAPTURE)
        keys.connect("key-pressed", self.key)
        self.win.add_controller(keys)
        self.lead = Gtk.accelerator_parse(self.config["lead"])
        self.leading = False
        self.win.connect("close-request", self.close)
        try:
            self.change(first)
        except Exception:
            self.close(None)
            raise
        threading.Thread(target=self.accept, daemon=True).start()
        self.win.present()
        if self.panels:
            self.focus(next(iter(self.skin.ids())))
        self.say("%s, then : the line, a number or hjkl a panel, z zoom, = equal, y copy, p paste, v the clipboard" % self.config["lead"])

    def greet(self):
        """the picture of the start, over the window; it takes no input, and goes by itself or with the first key"""
        path, shown = self.config["splash"], self.config["splash_seconds"]
        path = os.path.join(APP, os.path.expanduser(path)) if path else ""
        if not shown or not os.path.isfile(path):
            return
        picture = Gtk.Picture(content_fit=Gtk.ContentFit.SCALE_DOWN, can_shrink=True, hexpand=True, vexpand=True,
                              margin_start=40, margin_end=40)
        picture.set_filename(path)
        self.splash = Gtk.Box(can_target=False)
        self.splash.add_css_class("splash")
        self.splash.append(picture)
        self.over.add_overlay(self.splash)
        fade = 0.4 if self.win.get_settings().get_property("gtk-enable-animations") else 0
        began = []

        def tick(_w, clock):
            began or began.append(clock.get_frame_time())       # counted from the first frame, not from the start
            left = shown + fade - (clock.get_frame_time() - began[0]) / 1e6
            if left <= 0:
                self.ungreet()
                return False
            self.splash.set_opacity(min(1, left / fade) if fade else 1)
            return True
        self.splash.add_tick_callback(tick)

    def ungreet(self):
        if self.splash:
            self.over.remove_overlay(self.splash)
            self.splash = None

    # -- the skin -------------------------------------------------------------------------
    def change(self, skin, force=False):
        """the window made as the skin says: the panels that stay go on, new ones start, the others end"""
        had, has = self.panels, {p["id"]: p for p in skin.panels()}
        same = lambda i: i in has and bare(had[i].spec) == bare(has[i])
        gone = [i for i in had if not same(i)]
        for i in gone:
            why = had[i].busy()
            if why and not force:
                raise BusError("%s: %s (skin! closes it all the same)" % (i, why))
        new = {}
        try:
            for i, spec in has.items():
                if i not in had or i in gone:
                    new[i] = (Scene if "scene" in spec else Term)(self, {k: v for k, v in spec.items() if k != "ratio"})
        except Exception:
            for p in new.values():
                p.end()
            raise
        for i in gone:
            self.panels.pop(i).end()
            self.boxes.pop(i).unparent()
            self.names.pop(i)
            self.here = None if self.here == i else self.here
        for i, panel in new.items():
            self.panels[i] = panel
            self.boxes[i] = self.box(i, panel)
            self.boxes[i].set_parent(self.board)
        self.skin = skin
        for n, i in enumerate(skin.ids(), 1):
            self.names[i].set_text("%d %s" % (n, i))
        self.board.queue_resize()

    def box(self, ident, panel):
        box = Gtk.Box(orientation=Gtk.Orientation.VERTICAL, overflow=Gtk.Overflow.HIDDEN)
        box.add_css_class("panel")
        name = Gtk.Label(xalign=0, ellipsize=Pango.EllipsizeMode.END)
        name.add_css_class("name")
        self.names[ident] = name
        box.append(name)
        box.append(panel.view)
        f = Gtk.EventControllerFocus()
        f.connect("enter", lambda _c: self.mark(ident))
        panel.view.add_controller(f)
        return box

    def v_skin(self, a, _c):
        words, force = [str(w) for w in a.get("words") or []], a.get("force") is True
        verb, rest = (words + [""])[0], words[1:]
        if verb == "help":
            return "skin " + HELP
        if verb == "list":
            return skins()
        if verb == "window":
            return self.size(rest)
        if verb == "read":
            if len(rest) != 1:
                raise BusError("skin read <name>")
            self.change(Skin(read_json(skin_file(rest[0]))), force)
            if self.here is None and self.panels:
                self.focus(self.skin.ids()[0])
            return self.skin.said()
        if verb == "save":
            if len(rest) > 1:
                raise BusError("skin save [name]")
            return self.save(rest[0] if rest else self.skin.name)
        new = Skin(self.current())
        new.before = self.skin.before
        goal = new.command(words, self.here, self.config["panels"])
        self.change(new, force)
        if goal:
            self.focus(goal)
        return new.said()

    def current(self):
        """the skin with what its panels hold now (a picture shown since)"""
        doc = self.skin.doc()
        for col in doc["columns"]:
            for p in col:
                p.update(self.panels[p["id"]].spec)
        return doc

    def save(self, name):
        if not re.fullmatch(NAME, name or ""):
            raise BusError("a name of letters, digits, _ - (skin save <name>)")
        zoomed = Skin(self.current())
        zoomed.before = self.skin.before
        zoomed.restore()                 # a zoom is for now, not for the file
        zoomed.name = self.skin.name = name
        d = state_dir()
        os.makedirs(d, exist_ok=True)
        path = os.path.join(d, name + ".json")
        fd, tmp = tempfile.mkstemp(dir=d, prefix=".skin-")
        with os.fdopen(fd, "w", encoding="utf-8") as h:
            json.dump(zoomed.doc(), h, ensure_ascii=False, indent=1)
        os.replace(tmp, path)
        return path

    def size(self, a):
        m = len(a) == 1 and re.fullmatch(r"(\d{3,5})x(\d{3,5})", a[0])
        if m:
            self.win.unfullscreen()
            self.win.unmaximize()
            self.win.set_default_size(int(m[1]), int(m[2]))
        elif a == ["max"]:
            self.win.maximize()
        elif a == ["full"]:
            self.win.fullscreen()
        elif a == ["normal"]:
            self.win.unfullscreen()
            self.win.unmaximize()
        else:
            raise BusError("skin window 1400x900 | max | full | normal")

    def mark(self, ident):
        if ident not in self.boxes:
            return
        if self.here in self.boxes:
            self.boxes[self.here].remove_css_class("here")
            if self.here != ident and self.panels[self.here].kind == "term":
                self.was = self.here
        self.here = ident
        self.boxes[ident].add_css_class("here")

    def focus(self, ident):
        self.panel(ident).view.grab_focus()

    def panel(self, ident, kind=None):
        p = self.panels.get(ident)
        if p is None:
            raise BusError("no panel %s (%s)" % (ident, ", ".join(self.panels)))
        if kind and p.kind != kind:
            raise BusError("%s is a %s, not a %s" % (ident, p.kind, kind))
        return p

    def find(self, path):
        path = os.path.expanduser(path)
        for base in (APP, self.cwd):
            if os.path.exists(os.path.join(base, path)):
                return os.path.join(base, path)
        raise BusError("no file %s" % path)

    # -- keys and the line --------------------------------------------------------------
    def key(self, _c, keyval, _code, state):
        self.ungreet()
        mods = state & Gtk.accelerator_get_default_mod_mask()
        typing = self.entry.has_focus() or isinstance(self.win.get_focus(), Gtk.Text)
        if self.leading:
            if keyval in (Gdk.KEY_Shift_L, Gdk.KEY_Shift_R):      # on the way to : or =
                return False
            self.leading = False
            ch = chr(Gdk.keyval_to_unicode(keyval) or 0)
            words = {"h": "focus x -", "l": "focus x", "j": "focus y", "k": "focus y -", "=": "equal",
                     "z": "unzoom" if self.skin.before else "zoom"}.get(ch)
            names = self.skin.ids()
            if ch == ":":
                self.entry.set_visible(True)
                self.entry.grab_focus()
            elif ch.isdigit() and 0 < int(ch) <= len(names):
                self.focus(names[int(ch) - 1])
            elif ch in COPY:
                getattr(self, COPY[ch])()
            elif words:
                self.line("skin " + words, self.tell)
            return True
        if keyval == self.lead[1] and mods == self.lead[2]:
            self.leading = True
            return True
        if not typing:
            return False
        if keyval == Gdk.KEY_Escape:
            self.leave()
            return True
        if keyval in (Gdk.KEY_Up, Gdk.KEY_Down) and self.past:
            self.at = min(max(self.at + (-1 if keyval == Gdk.KEY_Up else 1), 0), len(self.past))
            self.entry.set_text((self.past + [""])[self.at])
            self.entry.set_position(-1)
            return True
        return False

    def leave(self):
        self.entry.set_visible(self.always)
        if self.here:
            self.focus(self.here)

    def entered(self, entry):
        line = entry.get_text()
        if not line.strip():
            return
        entry.set_text("")
        self.past = [x for x in self.past if x != line][-99:] + [line]
        self.at = len(self.past)
        if not self.always:
            self.leave()
        self.line(line, self.tell)

    def tell(self, ok, v):
        self.say("ok" if v is None else v if isinstance(v, str) else json.dumps(v, ensure_ascii=False), not ok)

    def say(self, text, bad=False):
        self.said.set_text(text.replace("\n", "  "))
        (self.said.add_css_class if bad else self.said.remove_css_class)("bad")

    def line(self, text, then, cwd=None):
        """one line of the bus -> then(ok, result)"""
        try:
            verb, args = lines.parse(text)
            if verb in ("intent", "table", "open", "run"):
                args.setdefault("cwd", cwd or self.cwd)
            r = self.bus.call(verb, args)
        except (BusError, OSError, ValueError) as e:
            return then(False, str(e))
        r.then(then) if isinstance(r, Later) else then(True, r)

    # -- the verbs ------------------------------------------------------------------------
    def accept(self):
        while True:
            try:
                conn, _ = self.listener.accept()
            except OSError:
                return
            Client(self, conn)

    def verbs(self):
        v = self.bus.verb
        v("panels", lambda a, c: {i: {"kind": self.panels[i].kind, "here": i == self.here, "rect": self.rect(i), **self.panels[i].info()} for i in self.skin.ids()}, "the panels and what they hold")
        v("skin", self.v_skin, "words, force: " + HELP)
        v("focus", lambda a, c: self.focus(need(a, "panel")), "panel")
        v("send", self.v_send, "to, text, enter=true: typed into that terminal as it is")
        v("read", lambda a, c: self.panel(need(a, "panel"), "term").text(), "panel: what a terminal shows now")
        v("selection", self.v_selection, "panel: the text selected in a terminal")
        v("paste", self.v_paste, "text, panel: pasted into a terminal, as from a clipboard (send types it)")
        v("spawn", self.v_spawn, "panel, cmd=[...], cwd: a command in an empty terminal panel")
        v("open", self.v_open, "place=<path>[:line[:col]]: in the Kakoune of this window")
        v("intent", self.v_intent, "id, params, confirm: in the Emacs without a window")
        v("xipe", self.v_xipe, "text: a line to Xipe Totec as it is (typed in the panel xipe, if there is one)")
        v("table", self.v_table, "id, params: an intent's answer, or xipe:functions, xipe:rows, xipe:classes, xipe:<method>, in VisiData (the panel table)")
        v("run", self.v_run, "book=<path>: its rows one by one")
        v("stop", self.v_stop, "the running book: stop in every empty status")
        v("show", lambda a, c: self.pictures(a)[0].show(self.find(need(a, "scene"))), "scene=<activity.json>, panel")
        v("activity", self.v_activity, "address, row: an event for the pictures and the subscribers")
        v("shot", self.v_shot, "path: the window as a PNG")

    def rect(self, ident):
        b = self.boxes[ident].compute_bounds(self.board)[1]
        return [round(n) for n in (b.get_x(), b.get_y(), b.get_width(), b.get_height())]

    # -- copying: the text goes to a command and comes from one (config.json copy, paste), not kept here -------
    def terminal(self, a):
        """the one named, else the one here; asked from the one here itself, the one before it"""
        ident = a.get("panel") or (self.here if self.here != a.get("from") else self.was)
        return self.panel(ident or "", "term")

    def v_selection(self, a, _c):
        t = self.terminal(a)
        text = t.view.get_text_selected(Vte.Format.TEXT) if t.view.get_has_selection() else ""
        if not text:
            raise BusError("nothing is selected in %s" % t.spec["id"])
        return text

    def v_paste(self, a, _c):
        t = self.terminal(a)
        if not t.pid:
            raise BusError("nothing runs in %s" % t.spec["id"])
        t.view.paste_text(str(need(a, "text")))
        self.focus(t.spec["id"])

    def through(self, cmd, text, then):
        """a command of the settings, beside the window -> then(its answer)"""
        def work():
            try:
                r = subprocess.run(cmd, input=text.encode(), env=child_env(), capture_output=True, timeout=10)
                ok, out = r.returncode == 0, (r.stderr if r.returncode else r.stdout).decode("utf-8", "replace")
            except (OSError, subprocess.SubprocessError) as e:
                ok, out = False, str(e)
            GLib.idle_add(lambda: (then(out) if ok else self.say(out.strip() or "%s failed" % cmd[0], True)) and False)
        threading.Thread(target=work, daemon=True).start()

    def copy(self):
        try:
            text = self.v_selection({}, None)
        except BusError as e:
            return self.say(str(e), True)
        self.win.get_clipboard().set(text)
        self.through(self.config["copy"], text, lambda _out: self.say("copied: %d letters" % len(text)))

    def paste(self):
        def put(text):
            try:
                self.v_paste({"panel": at, "text": text}, None)
            except BusError as e:
                self.say(str(e), True)
        at = self.here
        self.through(self.config["paste"], "", put)

    def paste_clipboard(self):
        try:
            self.terminal({}).view.paste_clipboard()
        except BusError as e:
            self.say(str(e), True)

    def v_send(self, a, _c):
        enter = str(a.get("enter", "true")) not in ("false", "False")
        self.panel(need(a, "to"), "term").send(str(need(a, "text")) + ("\r" if enter else ""))

    def v_spawn(self, a, _c):
        cmd = need(a, "cmd")
        cmd = shlex.split(cmd) if isinstance(cmd, str) else cmd
        self.panel(need(a, "panel"), "term").give(cmd, a.get("cwd"))

    def v_open(self, a, _c):
        place, pos = str(need(a, "place")), []
        while not os.path.exists(os.path.join(a.get("cwd") or self.cwd, place)) and place.rpartition(":")[2].isdigit() and len(pos) < 2:
            place, _, n = place.rpartition(":")
            pos.insert(0, n)
        path = os.path.abspath(os.path.join(a.get("cwd") or self.cwd, os.path.expanduser(place)))
        if not os.path.isfile(path):
            raise BusError("no file %s" % path)
        ed = [i for i, p in self.panels.items() if p.spec.get("editor") == "kakoune"]
        if not ed or not self.panels[ed[0]].pid:
            raise BusError('no running panel with "editor": "kakoune"')
        q = lambda s: "'" + s.replace("'", "''") + "'"
        cmd = "evaluate-commands -client tzp " + q("edit -existing -- %s %s" % (q(path), " ".join(pos)))
        r = subprocess.run(["kak", "-p", self.session], input=cmd, text=True, capture_output=True, timeout=5)
        if r.returncode:
            raise BusError("kak: " + (r.stderr.strip() or "exited %d" % r.returncode))
        self.focus(ed[0])
        return {"path": path, "at": pos}

    def v_intent(self, a, _c):
        its = intents.load()
        it = its.get(need(a, "id"))
        if not it:
            raise BusError("no intent %s" % a["id"])
        later = Later()

        def work():
            try:
                out = (True, intents.run(it, a.get("params") or {}, a.get("cwd") or self.cwd, str(a.get("confirm")) == "True"))
            except (BusError, OSError) as e:
                out = (False, str(e))
            GLib.idle_add(lambda: later.settle(*out) and False)
        threading.Thread(target=work, daemon=True).start()
        return later

    def v_xipe(self, a, _c):
        text = str(need(a, "text"))
        talks = self.panels.get("xipe")
        if talks and talks.kind == "term" and talks.pid:
            return talks.send(text + "\r")
        later = Later()

        def work():
            try:
                said, ok = Xipe().line(text)
                out = (ok, said)
            except (BusError, OSError, ValueError) as e:
                out = (False, str(e))
            GLib.idle_add(lambda: later.settle(*out) and False)
        threading.Thread(target=work, daemon=True).start()
        return later

    def v_table(self, a, _c):
        cmd = ["tzp", "table", need(a, "id")] + ["%s=%s" % kv for kv in (a.get("params") or {}).items()]
        self.panel("table", "term").give(cmd, a.get("cwd"))
        self.focus("table")

    def pictures(self, a):
        ps = [p for i, p in self.panels.items() if p.kind == "picture" and a.get("panel") in (None, i)]
        if not ps:
            raise BusError("no picture panel")
        return ps

    def v_activity(self, a, _c):
        ev = {"address": need(a, "address"), "row": a.get("row")}
        for p in self.panels.values():
            if p.kind == "picture" and p.picture:
                p.picture.event(ev)
        return self.bus.publish("activity", ev)

    def v_shot(self, a, _c):
        child = self.win.get_child()
        w, h = child.get_width(), child.get_height()
        snap = Gtk.Snapshot()
        Gtk.WidgetPaintable.new(child).snapshot(snap, w, h)
        node = snap.to_node()
        if node is None:
            raise BusError("nothing is drawn yet")
        tex = self.win.get_renderer().render_texture(node, Graphene.Rect().init(0, 0, w, h))
        if not tex.save_to_png(os.path.abspath(need(a, "path"))):
            raise BusError("not written: %s" % a["path"])
        return [w, h]

    # -- a book ------------------------------------------------------------------------------
    def v_run(self, a, _c):
        if self.running:
            raise BusError("a book is running: %s (stop)" % self.running["path"])
        path = os.path.abspath(os.path.join(a.get("cwd") or self.cwd, os.path.expanduser(need(a, "book"))))
        self.running = {"path": path, "doc": book.load(path), "cwd": a.get("cwd") or self.cwd, "later": Later()}
        GLib.idle_add(self.next_row)
        return self.running["later"]

    def v_stop(self, _a, _c):
        if not self.running:
            raise BusError("no book is running")
        n = 0
        for r in self.running["doc"]["rows"]:
            if not r["status"].strip():
                r["status"], n = "stop", n + 1
        return n

    def next_row(self):
        run = self.running
        doc = run["doc"]
        try:
            row, because = book.next_row(doc)
            if row is None:
                book.save(doc, run["path"])
                self.running = None
                count = collections.Counter(r["status"] for r in doc["rows"])
                run["later"].settle(True, dict(count))
                return False
            if because:
                self.status(row, "skip", "#%s failed" % because)
            else:
                self.send_row(run, row)
        except (BusError, OSError) as e:
            if row is None or isinstance(e, OSError):     # the book itself cannot be written: no going on
                self.running = None
                run["later"].settle(False, str(e))
            else:
                self.status(row, "send-failed", str(e))
        return False

    def send_row(self, run, row):
        doc, dest, wait = run["doc"], row["input"].strip(), book.wait_of(run["doc"], row)
        row["status"] = "sent"
        if dest in ("t", "bus"):       # t: tezcatl's letter for its own command line
            quote = lambda v: v.replace("\\", "\\\\").replace('"', '\\"')
            self.line(book.expand(doc, row, quote), lambda ok, v: self.status(row, "done" if ok else "err", "" if ok else v), run["cwd"])
            return
        term = self.panel(dest, "term")
        start = term.row()
        term.send(lines.typed(book.expand(doc, row, lambda v: v.replace(";", ";;"))))
        until = time.monotonic() + wait

        def look():
            hit = book.match(doc["keys"], term.text(start).split("\n"))
            if hit:
                self.status(row, hit[0], hit[1])
            elif time.monotonic() >= until:
                self.status(row, "done", "")
            else:
                return True
            return False
        GLib.timeout_add(50, look)

    def status(self, row, status, note):
        run = self.running
        row["status"], row["note"] = status, " ".join(str(note).split())[:300]
        self.bus.publish("run", {"book": run["path"], "id": row["id"], "status": status, "note": row["note"]})
        try:
            book.save(run["doc"], run["path"])
        except OSError as e:
            self.running = None
            return run["later"].settle(False, str(e))
        GLib.idle_add(self.next_row)

    def close(self, _w):
        self.listener.close()
        try:
            os.unlink(self.socket)
        except OSError:
            pass
        for p in self.panels.values():
            p.end()
        return False


COPY = {"y": "copy", "p": "paste", "v": "paste_clipboard"}      # after the lead key
NAME = r"[A-Za-z0-9][A-Za-z0-9_-]{0,63}"


def bare(spec):
    return {k: v for k, v in spec.items() if k != "ratio"}


def read_json(path):
    with open(path, encoding="utf-8") as h:
        return json.load(h)


def settings():
    out = read_json(os.path.join(APP, "layouts/config.json"))
    mine = os.path.join(os.environ.get("XDG_CONFIG_HOME") or os.path.expanduser("~/.config"), "tezcatlipoca/config.json")
    if os.path.exists(mine):
        doc = read_json(mine)
        out["panels"].update(doc.pop("panels", {}))
        out.update(doc)
    return out


def state_dir():
    return os.path.join(os.environ.get("XDG_STATE_HOME") or os.path.expanduser("~/.local/state"), "tezcatlipoca/skins")


def skins():
    names = lambda d: {f[:-5] for f in (os.listdir(d) if os.path.isdir(d) else []) if f.endswith(".json") and not f.startswith(".")}
    return sorted(names(state_dir()) | names(os.path.join(APP, "layouts")) - {"config"})


def skin_file(name):
    """a saved skin's name (yours first, then the ones shipped), or a path to a file"""
    if re.fullmatch(NAME, name):
        for d in (state_dir(), os.path.join(APP, "layouts")):
            p = os.path.join(d, name + ".json")
            if os.path.exists(p) and not (name == "config"):
                return p
        raise BusError("no skin %s (%s)" % (name, ", ".join(skins())))
    return name


def main(skin, cwd):
    GLib.set_prgname("tezcatlipoca")        # the window's class: python3 otherwise, and grouped with any other
    failed = []
    app = Gtk.Application(application_id="io.github.crux_xurc.tezcatlipoca", flags=Gio.ApplicationFlags.NON_UNIQUE)

    def start(app):
        try:
            app.window = Window(app, skin, cwd)
        except (BusError, OSError, ValueError, KeyError) as e:
            failed.append(e)
            app.quit()
    app.connect("activate", start)
    GLib.unix_signal_add(GLib.PRIORITY_DEFAULT, 15, lambda: app.window.win.close() or False)
    app.run(None)
    if failed:
        raise BusError(str(failed[0]))
