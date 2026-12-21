"""tzp: the window and the lines that reach it."""
import glob
import json
import os
import re
import shlex
import subprocess
import sys
import tempfile
import time

from . import intents
from .bus import APP, BusError, Remote, socket_path
from .xipe import Xipe, talk

HELP = """tzp window [--skin NAME|FILE] [--cwd DIR]  the window
tzp skin[!] ...                          sizes and places of its panels (tzp skin help; ! : closes what still runs)
tzp bus start|stop|status                the bus: it starts by itself, and goes on when the window closes
tzp emacs start|stop|status              the Emacs without a window that runs the intents
tzp intent[!] ID [name=value ...]        an intent here, its answer as JSON (! : one that discards)
tzp table ID [name=value ...]            an intent's answer in VisiData, in this terminal
tzp table xipe:functions|xipe:rows|xipe:classes|xipe:METHOD [name=value ...]   Xipe Totec's tables
tzp table grid:FILE                      the objects of a grid (FILE: their JSON lines), read again when they change
tzp table tzp:panels|tzp:verbs           the window's panels (what each is, where, folded; keys make the skin's lines) / the dictionary of the bus
tzp xipe [LINE]                          a line to Xipe Totec as it is; none: the dialogue, in this terminal
tzp selection [PANEL]                    the text selected in a terminal of the window, as it is
tzp paste [PANEL]                        stdin pasted there; no panel: the terminal you are in, or came from
tzp book ID OUT                          an intent's answer as a run book (its result.book), to look at and then run
tzp work [-k] WORK [PLACE]               a witness work in the window: its steps (witness:WORK) and its targets' terminals, on a line of their own (PLACE: a line); works side by side each have their own (flow-WORK, w-WORK-TARGET)
tzp launch [-k] [--at PLACE] [--id ID] CMD ...  any program in a new panel of its own (PLACE: line [order [part]]; new, the default: a line of its own)
tzp witness [-k] WORK [PLACE]            witness tui of that work in a panel of its own (witness-WORK): one panel a work, as many as you like
tzp float [TITLE] < TEXT                 the text shown whole over the window, a little larger (Esc q f closes it)
tzp keep PATH                            PATH kept in the kill ring, second: behind the text copied last (the next ones third ...)
tzp tail NAME PATH [--key FIELD]         a JSON-lines file (or the newest of a directory) as events record:NAME/<FIELD's value>
tzp listen TOPIC ...                     what the bus tells, a line each
tzp VERB ...                             any verb of the bus and the window (tzp verbs)
tzp grid make [W H] PATH [--style dots|lines|both] [--colour C]   a grid of cells W × H pixels to lay under a terminal
                                         (skin under); no W H: this terminal's letter's cell
tzp grid size PATH | del PATH            a grid's two numbers / a grid gone (only a grid)
tzp grid canvas FILE [--grid G] [--at PLACE] [--editor CMD]   FILE in an editor (nvim +Grid) over a grid of its cells,
                                         and the table of its objects (grid:FILE.objects.jsonl) beside it
tzp group objects=F col= row= cols= rows= [name=] < TEXT   a rectangle of cells, an object of F (the editor says it)
tzp tools                                your tools ($XDG_CONFIG_HOME/tezcatlipoca/tools/*.json): their verbs are the bus's
-k (launch, work, witness, grid, and any line whose answer names a path: shot, skin save): that path kept as tzp keep keeps it"""


def show(v):
    if v is not None:
        print(v if isinstance(v, str) else json.dumps(v, ensure_ascii=False, indent=1))


def option(argv, name, default=None):
    if name in argv:
        i = argv.index(name)
        if i + 1 >= len(argv):
            raise BusError(name + " needs a value")
        v = argv[i + 1]
        del argv[i:i + 2]
        return v
    return default


def emacs(what):
    def client(form):
        return subprocess.run([intents.emacs_bin("emacsclient"), "-s", intents.server(), "--eval", form], capture_output=True, text=True)
    up = client("(emacs-pid)")
    if what == "status":
        return show("running, pid " + up.stdout.strip() if up.returncode == 0 else "not running")
    if what == "stop":
        if up.returncode == 0:
            client("(kill-emacs)")
        return
    if what != "start":
        raise BusError("tzp emacs start|stop|status")
    if up.returncode == 0:
        return show("already running, pid " + up.stdout.strip())
    r = subprocess.run([intents.emacs_bin("emacs"), "-Q", "--daemon=" + intents.server(), "-l", os.path.join(APP, "emacs/init.el")],
                       capture_output=True, text=True)
    if r.returncode:
        raise BusError("Emacs did not start: " + r.stderr.strip()[-600:])
    show("running (no window), server " + intents.server())


def the_bus(what):
    if what == "start":
        Remote().close()
    elif what not in ("stop", "status"):
        raise BusError("tzp bus start|stop|status")
    try:
        r = Remote(begin=False)
    except BusError:
        return show("not running")
    if what == "stop":
        r.ask("quit")
        r.file.read()                # until it is gone
        return
    b = r.ask("bus")
    ws = b.get("ws") or {}
    show("running, pid %d%s%s%s" % (b["pid"], ", a window" if b["window"] else ", no window", ", a book runs" if b["running"] else "",
                                    ", WebSocket at ws://127.0.0.1:%d/" % ws["port"] if "port" in ws else ""))


def window(skin, cwd):
    """the bus first, then the window (window/, in Rust) in this process's place"""
    prog = os.environ.get("TZP_WINDOW") or os.path.join(APP, "window/target/release/tzp-window")
    if not os.access(prog, os.X_OK):
        raise BusError("no %s (in app/window: cargo build --release)" % prog)
    r = Remote()
    b = r.ask("bus")
    if b["app"] != APP and not b["window"] and not b["running"]:
        r.ask("quit")                   # of an older package, and nobody uses it
        r.file.read()                   # until it is gone
        Remote().close()
    r.close()
    sys.stdout.flush()
    os.execve(prog, [prog, "--skin", skin, "--cwd", cwd], dict(os.environ, TZP_APP=APP, TZP_SOCKET=socket_path()))


def named(words):
    """name=value ... -> a dict"""
    bad = [w for w in words if "=" not in w]
    if bad:
        raise BusError("name=value, not %s" % bad[0])
    return dict(w.split("=", 1) for w in words)


def table(ident, params):
    if not ident.startswith(("xipe:", "tzp:", "witness:", "grid:")):
        it = intents.load().get(ident)
        if not it or not (it.get("result") or {}).get("table"):
            raise BusError("%s declares no table" % ident if it else "no intent %s" % ident)
    with tempfile.TemporaryDirectory(prefix="tzp-") as d:
        p = os.path.join(d, re.sub(r"[^A-Za-z0-9._-]", "_", ident) + ".tzp")
        with open(p, "w", encoding="utf-8") as h:
            json.dump({"id": ident, "params": params, "cwd": os.getcwd()}, h)
        env = dict(os.environ, PYTHONPATH=APP)
        return subprocess.call(["vd", "--config", os.path.join(APP, "visidata/tzp_vd.py"), p], env=env)


def follow(path):
    """rows added from now on; a directory: its newest file, going on to a newer one"""
    newest = lambda: max(glob.glob(os.path.join(path, "*.jsonl")), default=None) if os.path.isdir(path) else path
    cur, f = newest(), None
    if cur and os.path.exists(cur):
        f = open(cur, encoding="utf-8")
        f.seek(0, 2)
    part = ""
    while True:
        got = f.readline() if f else ""
        if got:
            part += got
            if part.endswith("\n"):
                yield part
                part = ""
            continue
        n = newest()
        if n and os.path.exists(n) and (f is None or n != cur):
            if f:
                f.close()
            cur, f, part = n, open(n, encoding="utf-8"), ""
            continue
        time.sleep(0.2)


def tail(argv):
    key = option(argv, "--key", "decision")
    if len(argv) != 2:
        raise BusError("tzp tail NAME PATH [--key FIELD]")
    name, r = argv[0], Remote()
    for line in follow(os.path.expanduser(argv[1])):
        try:
            row = json.loads(line)
        except ValueError:
            continue
        if isinstance(row, dict):
            ext = os.path.splitext(str(row.get("path") or "").split("?")[0])[1][1:].lower()
            r.ask("activity", address="record:%s/%s" % (name, row.get(key)), row={"ext": ext, **row})


def kept(path):
    """-k: the path kept in the kill ring, behind the text copied last (the bus counts the ones kept after it)"""
    if not path:
        raise BusError("-k: no path to keep (witness locate says none: a newer witness says it)")
    got = Remote().ask("keep", path=os.path.abspath(path))
    print("kept in the kill ring, %s: %s" % (got["at"], got["path"]), file=sys.stderr)


def launch(argv):
    """a program in a panel made for it: its id the program's name (gophertube, gophertube2 ...), here's directory"""
    at, ident = "new", None
    while len(argv) > 1 and argv[0] in ("--at", "--id"):
        if argv[0] == "--at":
            at = argv[1]
        else:
            ident = argv[1]
        argv = argv[2:]
    if not argv:
        raise BusError("tzp launch [-k] [--at PLACE] [--id ID] CMD ...")
    r = Remote()
    try:
        if not ident:
            have = r.ask("panels") or {}
            base = re.sub(r"[^A-Za-z0-9_-]", "_", os.path.basename(argv[0])) or "program"
            base = base if base[0].isalpha() else "p" + base
            ident = next(i for i in [base] + ["%s%d" % (base, n) for n in range(2, 1000)] if i not in have)
        got = r.ask("panel", spec={"id": ident, "cmd": argv, "cwd": os.getcwd(), "doc": shlex.join(argv)}, place=at)
        r.ask("focus", panel=got["id"])
    finally:
        r.close()
    return "%s at %s: %s" % (got["id"], got["place"], shlex.join(argv))


def main(argv):
    if not argv or argv[0] in ("-h", "--help", "help"):
        return print(HELP)
    cmd, rest = argv[0], argv[1:]
    keep = "-k" in rest and cmd in ("launch", "work", "witness", "grid")
    if keep:
        rest.remove("-k")
    if cmd == "window":
        return window(option(rest, "--skin", "default"), os.path.abspath(option(rest, "--cwd", ".")))
    if cmd == "bus":
        return the_bus(rest[0] if rest else "status")
    if cmd == "emacs":
        return emacs(rest[0] if rest else "status")
    if cmd == "xipe":
        if not rest:
            return talk()
        said, ok = Xipe().line(rest[0] if len(rest) == 1 else shlex.join(rest))
        print(said.rstrip("\n"))
        return 0 if ok else 1
    if cmd in ("selection", "paste"):
        if len(rest) > 1:
            raise BusError("tzp %s [PANEL]" % cmd)
        a = {"text": sys.stdin.buffer.read().decode("utf-8", "replace")} if cmd == "paste" else {}
        got = Remote().ask(cmd, panel=rest[0] if rest else None, **{"from": os.environ.get("TZP_PANEL")}, **a)
        if cmd == "selection":
            sys.stdout.write(got)
        return
    if cmd == "tail":
        return tail(rest)
    if cmd == "work":
        if len(rest) not in (1, 2):
            raise BusError("tzp work WORK [PLACE]")
        from .tzp_sheets import lay_out, locate
        said = lay_out(rest[0], rest[1] if len(rest) > 1 else "new")
        if keep:
            kept(locate(rest[0]).get("path") or "")
        return show(said)
    if cmd == "grid":
        from . import grid
        said, path = grid.main(rest, Remote)
        if keep and path:
            kept(path)
        return show(said)
    if cmd == "group":
        # a rectangle of a grid's cells as an object: objects=FILE col= row= cols= rows= [name= canvas=], its letters on stdin
        a = named(rest)
        if not sys.stdin.isatty():
            a["text"] = sys.stdin.buffer.read().decode("utf-8", "replace")
        return show(Remote().ask("group", cwd=os.getcwd(), panel=os.environ.get("TZP_PANEL"), **a))
    if cmd == "float":
        if sys.stdin.isatty() or len(rest) > 1:
            raise BusError("tzp float [TITLE] < TEXT: the text shown whole over the window")
        return show(Remote().ask("float", text=sys.stdin.buffer.read().decode("utf-8", "replace"), title=rest[0] if rest else ""))
    if cmd == "launch":
        said = launch(rest)
        if keep:
            kept(os.getcwd())
        return show(said)
    if cmd == "witness":
        if len(rest) not in (1, 2):
            raise BusError("tzp witness WORK [PLACE]")
        from .tzp_sheets import locate, witness_panel
        said = witness_panel(rest[0], rest[1] if len(rest) > 1 else "new")
        if keep:
            kept(locate(rest[0]).get("path") or "")
        return show(said)
    if cmd == "listen":
        r = Remote()
        r.ask("subscribe", topics=rest or ["*"])
        for topic, data in r.events():
            print(json.dumps({"topic": topic, "data": data}, ensure_ascii=False), flush=True)
        return
    if cmd == "table":
        if not rest:
            raise BusError("tzp table ID [name=value ...]")
        return table(rest[0], named(rest[1:]))
    show(Remote().ask("line", text=shlex.join(argv), cwd=os.getcwd()))


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except BusError as e:
        print("! %s" % e, file=sys.stderr)
        sys.exit(1)
    except KeyboardInterrupt:
        sys.exit(130)
