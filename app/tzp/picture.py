"""A picture moved by events: an SVG drawn by librsvg, its objects changed by the rules of an activity.json (activity.py).

librsvg runs no script and no animation, so nothing of the picture moves by itself. The still part is drawn once into a
texture and again only when an object's look changes; what moves is drawn over it by GTK (a flying text, or an object
taken out of the still part while it pulses, blinks, travels or is turned)."""
import bisect
import json
import math
import os
import xml.etree.ElementTree as ET

import cairo
import gi
gi.require_version("Gtk", "4.0")
gi.require_version("Gdk", "4.0")
gi.require_version("Gsk", "4.0")
gi.require_version("Graphene", "1.0")
gi.require_version("Rsvg", "2.0")
from gi.repository import Gdk, Gio, GLib, Graphene, Gsk, Gtk, Pango, Rsvg

from .activity import Rules, paths
from .bus import BusError

MERGE_MS = 150      # the same text on the same way within this: one, with a count
SVG_NS = "http://www.w3.org/2000/svg"


def flat(path):
    """a path as points with their distance from the start: [(distance, x, y)] (Gsk.PathMeasure cannot be asked from Python)"""
    cr = cairo.Context(cairo.ImageSurface(cairo.FORMAT_A8, 1, 1))
    cr.set_tolerance(0.05)
    path.to_cairo(cr)
    out, start = [], None
    for kind, pts in cr.copy_path_flat():
        if kind == cairo.PATH_CLOSE_PATH:
            pts = start
        if kind == cairo.PATH_MOVE_TO:
            start = pts
        x, y = pts
        step = 0 if not out or kind == cairo.PATH_MOVE_TO else math.hypot(x - out[-1][1], y - out[-1][2])
        out.append(((out[-1][0] if out else 0) + step, x, y))
    return out


class Picture(Gtk.Widget):
    def __init__(self, path):
        super().__init__(hexpand=True, vexpand=True)
        self.path = os.path.abspath(path)
        with open(self.path, encoding="utf-8") as h:
            self.rules = Rules(json.load(h))
        self.image = os.path.normpath(os.path.join(os.path.dirname(self.path), self.rules.image))
        self.tree = ET.parse(self.image)
        self.objects = {e.get("id"): e for e in self.tree.iter() if e.get("id")}
        self.first_text = {}
        self.state, self.timers, self.over = {}, {}, {}
        self.flying, self.dropped, self.events = [], 0, 0
        self.problems = self.rules.problems + ["no object %s in the picture" % i for i in self.rules.ids() if i not in self.objects]
        self.curves = {}
        for i, e in self.objects.items():
            p = e.tag == "{%s}path" % SVG_NS and e.get("d") and Gsk.Path.parse(e.get("d"))
            if p and len(flat(p)) > 1:
                self.curves[i] = flat(p)
        self.texture, self.size, self.handle, self.tick = None, None, None, None
        self.load()

    # -- the still part ---------------------------------------------------------
    def load(self):
        ET.register_namespace("", SVG_NS)
        data = ET.tostring(self.tree.getroot())
        stream = Gio.MemoryInputStream.new_from_bytes(GLib.Bytes.new(data))
        self.handle = Rsvg.Handle.new_from_stream_sync(stream, Gio.File.new_for_path(self.image), 0, None)
        has, box = self.handle.get_intrinsic_dimensions()[4:6]
        if not has:
            raise BusError("%s has no viewBox" % self.image)
        self.box = (box.x, box.y, box.width, box.height)
        self.texture = None

    def look(self, st):
        css = ""
        if "fill" in st: css += "fill:%s!important;" % st["fill"]
        if "stroke" in st: css += "stroke:%s!important;" % st["stroke"]
        if "width" in st: css += "stroke-width:%s!important;" % st["width"]
        if "visibility" in st: css += "visibility:%s!important;" % st["visibility"]
        if "glow" in st: css += "filter:drop-shadow(0 0 4px %s)!important;" % st["glow"]
        return css

    def draw(self, w, h, ident=None):
        sc = self.get_scale_factor()
        surface = cairo.ImageSurface(cairo.FORMAT_ARGB32, max(1, w * sc), max(1, h * sc))
        cr = cairo.Context(surface)
        cr.scale(sc, sc)
        r = Rsvg.Rectangle()
        r.x, r.y, r.width, r.height = 0, 0, w, h
        if ident:
            self.handle.render_layer(cr, "#" + ident, r)
        else:
            self.handle.render_document(cr, r)
        surface.flush()
        return Gdk.MemoryTexture.new(surface.get_width(), surface.get_height(), Gdk.MemoryFormat.B8G8R8A8_PREMULTIPLIED,
                                     GLib.Bytes.new(bytes(surface.get_data())), surface.get_stride())

    def prepare(self, w, h):
        if self.texture and self.size == (w, h):
            return
        looks = {i: self.look(st) for i, st in self.state.items()}
        moving = [i for i, st in self.state.items() if "anim" in st or "deg" in st]
        css = lambda hidden: "".join("#%s{%s}" % (i, c + ("visibility:hidden!important;" if i in hidden else "")) for i, c in looks.items()).encode()
        self.over = {}
        self.handle.set_stylesheet(css([]))
        for i in moving:
            self.over[i] = self.draw(w, h, i)
        self.handle.set_stylesheet(css(moving))
        self.texture, self.size = self.draw(w, h), (w, h)

    # -- drawing ------------------------------------------------------------------
    def do_snapshot(self, snap):
        W, H = self.get_width(), self.get_height()
        if W < 2 or H < 2:
            return
        x0, y0, vw, vh = self.box
        k = min(W / vw, H / vh)
        w, h = round(vw * k), round(vh * k)
        snap.translate(Graphene.Point().init((W - w) / 2, (H - h) / 2))
        self.prepare(w, h)
        whole = Graphene.Rect().init(0, 0, w, h)
        snap.append_texture(self.texture, whole)
        now = GLib.get_monotonic_time() / 1000
        for i, tex in self.over.items():
            st = self.state[i]
            t = (now - st["since"]) / st.get("period", 1000) % 1
            snap.save()
            if st.get("anim") == "pulse":
                snap.push_opacity(1 - 0.7 * (1 - abs(2 * t - 1)))
            elif st.get("anim") == "blink":
                snap.push_opacity(1 if t < 0.5 else 0)
            elif st.get("anim") == "travel":
                x, y = self.at(st["path"], t)
                snap.translate(Graphene.Point().init(x * k, y * k))
            if "deg" in st:
                ok, _ink, logical = self.handle.get_geometry_for_layer("#" + i, self.viewport(w, h))
                cx, cy = logical.x + logical.width / 2, logical.y + logical.height / 2
                snap.translate(Graphene.Point().init(cx, cy))
                snap.rotate(st["deg"])
                snap.translate(Graphene.Point().init(-cx, -cy))
            snap.append_texture(tex, whole)
            if st.get("anim") in ("pulse", "blink"):
                snap.pop()
            snap.restore()
        for f in self.flying:
            done = (now - f["since"]) / f["ms"]
            leg = min(int(done), len(f["way"]) - 1)
            name = f["way"][leg]
            t = min(1, done - leg)
            x, y = self.at(name.lstrip("-"), 1 - t if name.startswith("-") else t)
            ended = done >= len(f["way"])
            self.say(snap, "✕" if ended and f["stop"] else f["text"], (x - x0) * k, (y - y0) * k, 15 * k, "#ff6b6b")
            if f["count"] > 1:
                self.say(snap, "×%d" % f["count"], (x - x0 + 13) * k, (y - y0 - 8) * k, 8 * k, "#ffe08a")

    def viewport(self, w, h):
        r = Rsvg.Rectangle()
        r.x, r.y, r.width, r.height = 0, 0, w, h
        return r

    def say(self, snap, text, x, y, px, colour):
        layout = self.create_pango_layout(text)
        fd = Pango.FontDescription("sans-serif")
        fd.set_absolute_size(px * Pango.SCALE)
        layout.set_font_description(fd)
        w, h = layout.get_pixel_size()
        snap.save()
        snap.translate(Graphene.Point().init(x - w / 2, y - h / 2))
        rgba = Gdk.RGBA()
        rgba.parse(colour)
        snap.append_layout(layout, rgba)
        snap.restore()

    def at(self, ident, t):
        points = self.curves[ident]
        want = points[-1][0] * t
        n = min(max(1, bisect.bisect_left(points, (want,))), len(points) - 1)
        (d0, x0, y0), (d1, x1, y1) = points[n - 1], points[n]
        part = (want - d0) / (d1 - d0) if d1 > d0 else 0
        return x0 + (x1 - x0) * part, y0 + (y1 - y0) * part

    # -- events ---------------------------------------------------------------------
    def event(self, event):
        self.events += 1
        for e in self.rules.effects(event):
            self.apply(e)

    def apply(self, e):
        kind = e["type"]
        if any(i not in self.curves for i in (p.lstrip("-") for p in paths(e))):
            return
        if kind == "fly":
            return self.fly(e)
        i = e["target"]
        if i not in self.objects:
            return
        if i in self.timers:
            GLib.source_remove(self.timers.pop(i))
        if kind == "reset":
            self.reset(i)
        else:
            st = self.state.setdefault(i, {"since": GLib.get_monotonic_time() / 1000})
            if kind == "color": st["fill"] = e["value"]
            elif kind == "stroke": st.update({"stroke": e["value"]}, **({"width": e["width"]} if e.get("width") else {}))
            elif kind == "glow": st["glow"] = e.get("color", "#0cf")
            elif kind in ("show", "hide"): st["visibility"] = "visible" if kind == "show" else "hidden"
            elif kind == "rotate": st["deg"] = e.get("deg", 0)
            elif kind == "text":
                el = self.objects[i]
                self.first_text.setdefault(i, el.text)
                el.text = str(e["value"])
                self.load()
            else:
                st.update(anim=kind, period=e.get("period_ms") or {"pulse": 1000, "blink": 500, "travel": 2000}[kind],
                          **({"path": paths(e)[0]} if kind == "travel" else {}))
                if e.get("color"):
                    st["fill"] = e["color"]
            if e.get("for_ms") is not None:
                self.timers[i] = GLib.timeout_add(int(e["for_ms"]), self.expire, i)
        self.texture = None
        self.wake()

    def expire(self, i):
        self.timers.pop(i, None)
        self.reset(i)
        self.texture = None
        self.wake()
        return False

    def reset(self, i):
        self.state.pop(i, None)
        if i in self.first_text:
            self.objects[i].text = self.first_text.pop(i)
            self.load()

    def fly(self, e):
        now, way, stop = GLib.get_monotonic_time() / 1000, paths(e), bool(e.get("stop"))
        for f in self.flying:
            if (f["text"], f["way"], f["stop"]) == (e["text"], way, stop) and now - f["since"] < MERGE_MS:
                f["count"] += 1
                return
        if len(self.flying) >= self.rules.max_flying:
            self.dropped += 1
            return
        self.flying.append({"text": e["text"], "way": way, "stop": stop, "since": now, "ms": e.get("period_ms", 1200), "count": 1})
        self.wake()

    # redrawn each frame only while something moves
    def wake(self):
        self.queue_draw()
        if self.tick is None and (self.flying or any("anim" in s for s in self.state.values())):
            self.tick = self.add_tick_callback(self.step)

    def step(self, _w, _clock):
        now = GLib.get_monotonic_time() / 1000
        self.flying = [f for f in self.flying if now - f["since"] < f["ms"] * len(f["way"]) + (600 if f["stop"] else 0)]
        self.queue_draw()
        if self.flying or any("anim" in s for s in self.state.values()):
            return True
        self.tick = None
        return False

    def info(self):
        return {"scene": self.path, "events": self.events, "flying": len(self.flying), "not_drawn": self.dropped,
                "changed": sorted(self.state), "problems": self.problems}
