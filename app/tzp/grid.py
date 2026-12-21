"""grids to lay under a terminal's letters (skin under): a picture of one cell, w × h pixels, the window lays again and again
from the corner of the letters' first cell. The two numbers are written in it (data-tzp-grid="W H"), so a path gives them back
(tzp grid size): what turns a point of an SVG into a column and a row."""
import json
import os
import re

from .bus import BusError

MARK = re.compile(rb'data-tzp-grid="([0-9.]+) ([0-9.]+)"')
STYLES = ("dots", "lines", "both")


def number(word, what):
    try:
        n = float(word)
    except ValueError:
        raise BusError("%s: a number of pixels, not %s" % (what, word))
    if not 0 < n <= 4096:
        raise BusError("%s: more than 0 (and at most 4096)" % what)
    return int(n) if n == int(n) else n


def svg(w, h, style="dots", colour="#8a8aa080"):
    """one cell: a dot in its middle, lines along its top and left, or both"""
    dot = '<circle cx="%s" cy="%s" r="%s" fill="%s"/>' % (w / 2, h / 2, max(0.8, min(w, h) / 10), colour)
    lines = '<rect width="%s" height="1" fill="%s"/><rect width="1" height="%s" fill="%s"/>' % (w, colour, h, colour)
    body = {"dots": dot, "lines": lines, "both": lines + dot}[style]
    return ('<svg xmlns="http://www.w3.org/2000/svg" width="%s" height="%s" viewBox="0 0 %s %s" data-tzp-grid="%s %s">%s</svg>\n'
            % (w, h, w, h, w, h, body))


def size(path):
    """a grid's two numbers, from its file"""
    try:
        with open(path, "rb") as f:
            m = MARK.search(f.read(4096))
    except OSError as e:
        raise BusError("%s: %s" % (path, e.strerror))
    if not m:
        raise BusError("%s is not a grid (tzp grid make makes one)" % path)
    return {"w": number(m.group(1).decode(), "w"), "h": number(m.group(2).decode(), "h"), "path": os.path.abspath(path)}


def is_grid(path):
    try:
        size(path)
        return True
    except BusError:
        return False


def make(w, h, path, style="dots", colour="#8a8aa080"):
    """the grid written at path (a grid already there is made again; another file is left as it is)"""
    if style not in STYLES:
        raise BusError("--style: %s" % " | ".join(STYLES))
    if not re.fullmatch(r"#[0-9a-fA-F]{3,8}|[a-zA-Z]+", colour):
        raise BusError("--colour: #rrggbb[aa] or a name, not %s" % colour)
    path = os.path.abspath(os.path.expanduser(path))
    if os.path.isdir(path):
        raise BusError("%s is a directory: a grid is a file (grid.svg)" % path)
    if os.path.exists(path) and not is_grid(path):
        raise BusError("%s is there and is not a grid: not written over" % path)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    w, h = number(w, "w"), number(h, "h")
    with open(path + ".part", "w") as f:
        f.write(svg(w, h, style, colour))
    os.replace(path + ".part", path)
    return {"w": w, "h": h, "path": path, "style": style}


def delete(path):
    """a grid gone; anything else is left"""
    path = os.path.abspath(os.path.expanduser(path))
    size(path)
    os.remove(path)
    return {"deleted": path}


def cell_here(remote, panel):
    """the letter's cell of a terminal panel (this one: TZP_PANEL), as the window says it"""
    if not panel:
        raise BusError("tzp grid make W H PATH (without W H: inside a terminal panel of the window, whose cell it takes)")
    got = (remote.ask("panels") or {}).get(panel) or {}
    if not got.get("cell"):
        raise BusError("%s: no letter's cell (not a terminal, or a window older than tzp grid)" % panel)
    return got["cell"]


def main(rest, remote):
    """tzp grid make|size|del ...: what to say, and the path to keep for -k"""
    usage = "tzp grid make [W H] PATH [--style dots|lines|both] [--colour C] | size PATH | del PATH"
    opts, words = {}, []
    it = iter(rest)
    for w in it:
        if w in ("--style", "--colour", "--color"):
            opts[w.lstrip("-").replace("color", "colour")] = next(it, None) or ""
        else:
            words.append(w)
    sub, args = (words[0], words[1:]) if words else ("", [])
    if sub == "make" and len(args) == 3:
        got = make(args[0], args[1], args[2], **opts)
    elif sub == "make" and len(args) == 1:
        w, h = cell_here(remote(), os.environ.get("TZP_PANEL"))
        got = make(w, h, args[0], **opts)
    elif sub == "size" and len(args) == 1 and not opts:
        got = size(os.path.expanduser(args[0]))
    elif sub in ("del", "delete") and len(args) == 1 and not opts:
        return delete(args[0]), None
    else:
        raise BusError(usage)
    return got, got["path"]


if __name__ == "__main__":
    print(json.dumps(svg(8, 16)))
