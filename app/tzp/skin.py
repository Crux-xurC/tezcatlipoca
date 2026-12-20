"""The skin: which panels the window holds, where, and how large. tezcatl's frame, and its `skin ...` lines written the
same way: the window is divided into lines along the main axis (h: columns side by side, v: rows), each line into its
panels, by whole-number ratios. A place is the line, then the order in it, from 1.

Pure: a command changes this object only; the window compares the panels before and after and draws. Saved as JSON:
  {"name": "x", "axis": "h", "ratio": [3, 2], "columns": [[{"id": "shell", "ratio": 1, ...the panel's own keys}], ...]}
"""
import copy
import re

from .bus import BusError

MAX_LINES, MAX_RATIO = 26, 1000
HELP = ("main 1,2 | sub 1,2 [line] | axis h/v | equal [-m/-s] | zoom [-m/-s] [n] | unzoom | add <panel> | add <line> [order] <panel> | "
        "add line [n] | del <panel> | del <line> <order> | del line [n] | switch ver a b [line] | switch hor a b | "
        "focus <panel> / <line> <order> / x / x - / y / y - | name <name> | save [name] | read <name> | list | window WxH/max/full/normal")


def number(word, low, high, what):
    if not re.fullmatch(r"\d{1,4}", word) or not low <= int(word) <= high:
        raise BusError("%s: %d to %d, got %s" % (what, low, high, word))
    return int(word)


def ratios(word, count, what):
    out = [number(w, 1, MAX_RATIO, "a ratio") for w in word.split(",")]
    if count is not None and len(out) != count:
        raise BusError("%s has %d, %d ratios given" % (what, count, len(out)))
    return out


class Skin:
    def __init__(self, doc):
        cols = doc.get("columns")
        if not isinstance(cols, list) or not cols or len(cols) > MAX_LINES:
            raise BusError("a skin has columns: [[panel, ...], ...]")
        self.name, self.axis = str(doc.get("name") or ""), doc.get("axis", "h")
        if self.axis not in ("h", "v"):
            raise BusError("axis is h or v")
        self.columns, seen = [], set()
        for col in cols:
            line = []
            for p in col:
                if not isinstance(p, dict) or not re.fullmatch(r"[A-Za-z][A-Za-z0-9_-]*", str(p.get("id"))):
                    raise BusError("a panel has an id (letters, digits, _ -): %s" % p)
                if p["id"] in seen:
                    raise BusError("the panel %s is there twice" % p["id"])
                seen.add(p["id"])
                line.append({"ratio": 1, **p})
            self.columns.append(line)
        self.ratio = list(doc.get("ratio") or [1] * len(cols))
        for r in self.ratio + [p["ratio"] for p in self.panels()]:
            if isinstance(r, bool) or not isinstance(r, int) or not 1 <= r <= MAX_RATIO:
                raise BusError("a ratio is a whole number, 1 to %d: %r" % (MAX_RATIO, r))
        if len(self.ratio) != len(cols):
            raise BusError("ratio has %d numbers for %d columns" % (len(self.ratio), len(cols)))
        self.before = None          # the sizes before a zoom

    def doc(self):
        return {"name": self.name, "axis": self.axis, "ratio": self.ratio, "columns": copy.deepcopy(self.columns)}

    def panels(self):
        return [p for col in self.columns for p in col]

    def ids(self):
        return [p["id"] for p in self.panels()]

    def place(self, ident):
        for c, col in enumerate(self.columns):
            for r, p in enumerate(col):
                if p["id"] == ident:
                    return c, r
        return None

    def at(self, line, order):
        c = number(line, 1, len(self.columns), "the line")
        if not self.columns[c - 1]:
            raise BusError("the line %d is empty" % c)
        return c - 1, number(order, 1, len(self.columns[c - 1]), "the order in the line") - 1

    def said(self):
        return "%s %s | %s" % (self.axis, ",".join(map(str, self.ratio)),
                               " | ".join(" ".join("%s:%d" % (p["id"], p["ratio"]) for p in c) or "(empty)" for c in self.columns))

    def rects(self, w, h, gap=4):
        """-> {id: (x, y, width, height)}"""
        out, size, other = {}, (w, h)[self.axis == "v"], (h, w)[self.axis == "v"]
        for (at, length), col in zip(shares(size, self.ratio, gap), self.columns):
            for (at2, length2), p in zip(shares(other, [p["ratio"] for p in col], gap), col):
                r = (at, at2, length, length2)
                out[p["id"]] = r if self.axis == "h" else (r[1], r[0], r[3], r[2])
        return out

    # -- the lines typed ------------------------------------------------------------------
    def command(self, words, here, catalogue):
        """-> the panel to focus | None"""
        if not words:
            return None
        verb, rest = words[0], words[1:]
        f = getattr(self, "do_" + verb, None)
        if not re.fullmatch("[a-z]+", verb) or f is None:
            raise BusError("no skin %s (skin %s)" % (verb, HELP))
        if verb not in ("zoom", "unzoom", "focus", "name"):
            self.before = None
        try:
            return f(rest, here, catalogue)
        except (IndexError, TypeError):
            raise BusError("skin %s: how? (skin %s)" % (verb, HELP))

    def line_of(self, here):
        at = self.place(here)
        return at[0] if at else 0

    def set_sub(self, c, values):
        for p, v in zip(self.columns[c], values):
            p["ratio"] = v

    def do_main(self, a, _h, _c):
        (word,) = exactly(a, 1, "main 1,2")
        self.ratio = ratios(word, len(self.columns), "the skin's lines")

    def do_sub(self, a, here, _c):
        if len(a) not in (1, 2):
            raise BusError("skin sub 1,2 [line]")
        c = number(a[1], 1, len(self.columns), "the line") - 1 if len(a) == 2 else self.line_of(here)
        self.set_sub(c, ratios(a[0], len(self.columns[c]), "the line %d" % (c + 1)))

    def do_axis(self, a, _h, _c):
        if a not in (["h"], ["v"]):
            raise BusError("skin axis h | v")
        self.axis = a[0]

    def do_equal(self, a, here, _c):
        main, sub, rest = which(a)
        exactly(rest, 0, "equal [-m | -s]")
        if main:
            self.ratio = [1] * len(self.ratio)
        if sub:
            c = self.line_of(here)
            self.set_sub(c, [1] * len(self.columns[c]))

    def do_zoom(self, a, here, _c):
        main, sub, rest = which(a)
        times = number(rest[0], 2, 100, "zoom") if rest else 10
        at = self.place(here)
        if not at:
            raise BusError("no panel to zoom")
        self.restore()
        self.before = (list(self.ratio), {p["id"]: p["ratio"] for p in self.panels()})
        if main and len(self.ratio) > 1:
            self.ratio = [times if i == at[0] else 1 for i in range(len(self.ratio))]
        if sub:
            self.set_sub(at[0], [times if i == at[1] else 1 for i in range(len(self.columns[at[0]]))])

    def do_unzoom(self, a, _h, _c):
        exactly(a, 0, "unzoom")
        if not self.before:
            raise BusError("nothing is zoomed")
        self.restore()

    def restore(self):
        if self.before:
            self.ratio = self.before[0]
            for p in self.panels():
                p["ratio"] = self.before[1].get(p["id"], p["ratio"])
            self.before = None

    def do_add(self, a, here, catalogue):
        if a[0] == "line":
            n = number(a[1], 1, len(self.columns) + 1, "the line") if len(a) > 1 else len(self.columns) + 1
            if len(self.columns) >= MAX_LINES:
                raise BusError("no more than %d lines" % MAX_LINES)
            self.columns.insert(n - 1, [])
            self.ratio.insert(n - 1, 1)
            return None
        *where, kind = a
        if kind not in catalogue:
            raise BusError("no panel %s (%s)" % (kind, ", ".join(sorted(catalogue))))
        spec = dict(catalogue[kind])
        if spec.pop("once", False) and kind in self.ids():
            raise BusError("%s is there, and there is only one" % kind)
        ident, n = kind, 2
        while ident in self.ids():
            ident, n = "%s%d" % (kind, n), n + 1
        if len(where) > 2:
            raise BusError("skin add [line [order]] <panel>")
        c = number(where[0], 1, len(self.columns), "the line (skin add line makes one)") - 1 if where else self.line_of(here)
        col = self.columns[c]
        r = number(where[1], 1, len(col) + 1, "the order in the line") - 1 if len(where) == 2 else len(col)
        share = max(1, round(sum(p["ratio"] for p in col) / len(col))) if col else 1
        col.insert(r, {**spec, "id": ident, "ratio": min(share, MAX_RATIO)})
        return ident

    def do_del(self, a, here, _c):
        if a[0] == "line":
            if len(a) > 2:
                raise BusError("skin del line [n]")
            n = number(a[1], 1, len(self.columns), "the line") if len(a) > 1 else len(self.columns)
            if self.columns[n - 1]:
                raise BusError("the line %d has panels" % n)
            if len(self.columns) == 1:
                raise BusError("the only line stays")
            del self.columns[n - 1], self.ratio[n - 1]
            return None
        at = self.place(a[0]) if len(a) == 1 else self.at(*a)
        if at is None:
            raise BusError("no panel %s (%s)" % (a[0], ", ".join(self.ids())))
        order = self.ids()
        gone = self.columns[at[0]].pop(at[1])["id"]
        if gone != here:
            return None
        i = order.index(gone)
        near = order[i + 1:i + 2] or order[max(0, i - 1):i]
        return near[0] if near else None

    def do_switch(self, a, here, _c):
        if a[0] == "ver" and len(a) in (3, 4):
            c = number(a[3], 1, len(self.columns), "the line") - 1 if len(a) == 4 else self.line_of(here)
            x, y = (number(w, 1, len(self.columns[c]), "the order in the line") - 1 for w in a[1:3])
            lists = [self.columns[c]]
        elif a[0] == "hor" and len(a) == 3:
            x, y = (number(w, 1, len(self.columns), "the line") - 1 for w in a[1:3])
            lists = [self.columns, self.ratio]
        else:
            raise BusError("skin switch ver a b [line] | hor a b")
        for li in lists:
            li[x], li[y] = li[y], li[x]

    def do_focus(self, a, here, _c):
        if a[0] in ("x", "y") and a[1:] in ([], ["-"]):
            return self.move(here, a[0], -1 if a[1:] else 1)
        if len(a) == 1:
            if self.place(a[0]) is None:
                raise BusError("no panel %s (%s)" % (a[0], ", ".join(self.ids())))
            return a[0]
        c, r = self.at(*a)
        return self.columns[c][r]["id"]

    def move(self, here, axis, step):
        at = self.place(here)
        if at is None:
            return (self.ids() or [None])[0]
        c, r = at
        if (axis == "x") == (self.axis == "h"):
            c += step
            while 0 <= c < len(self.columns) and not self.columns[c]:
                c += step
            if not 0 <= c < len(self.columns):
                return here
            return self.columns[c][min(r, len(self.columns[c]) - 1)]["id"]
        return self.columns[c][min(max(r + step, 0), len(self.columns[c]) - 1)]["id"]

    def do_name(self, a, _h, _c):
        (self.name,) = exactly(a, 1, "name <name>")

    # -- the mouse ----------------------------------------------------------------------------
    def border(self, x, y, w, h, gap=4, slack=3):
        """the border at a point -> (line | None: between lines, the index before it) | None"""
        main, sub = (x, y) if self.axis == "h" else (y, x)
        size, other = (w, h) if self.axis == "h" else (h, w)
        lines = shares(size, self.ratio, gap)
        for i, (at, length) in enumerate(lines[:-1]):
            if at + length - slack <= main <= at + length + gap + slack:
                return None, i
        for c, (at, length) in enumerate(lines):
            if at <= main <= at + length:
                for i, (at2, length2) in enumerate(shares(other, [p["ratio"] for p in self.columns[c]], gap)[:-1]):
                    if at2 + length2 - slack <= sub <= at2 + length2 + gap + slack:
                        return c, i
        return None

    def drag(self, border, start, by, size, gap=4):
        """start: the ratios when the border was taken; by: pixels moved since -> the ratios now, in hundredths"""
        c, i = border
        lengths = [n for _, n in shares(size, start, gap)]
        by = max(20 - lengths[i], min(by, lengths[i + 1] - 20))
        lengths[i] += by
        lengths[i + 1] -= by
        total = sum(lengths) or 1
        now = [max(1, round(100 * n / total)) for n in lengths]
        self.before = None
        if c is None:
            self.ratio = now
        else:
            self.set_sub(c, now)


def exactly(a, n, how):
    if len(a) != n:
        raise BusError("skin " + how)
    return a


def which(a):
    flags, rest = [w for w in a if w in ("-m", "-s")], [w for w in a if w not in ("-m", "-s")]
    return not flags or "-m" in flags, not flags or "-s" in flags, rest


def shares(size, parts, gap):
    """size cut by ratios with gaps between -> [(start, length)], the last to the very end"""
    free, total, out, at, used = max(0, size - gap * (len(parts) - 1)), sum(parts), [], 0, 0
    for i, p in enumerate(parts):
        used += p
        end = round(free * used / total) + gap * i
        out.append((at, max(0, end - at)))
        at = end + gap
    return out
