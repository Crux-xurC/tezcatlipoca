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

from . import book, intents, lines
from .bus import BusError, Remote
from .xipe import Xipe, talk

APP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
HELP = """tzp window [--skin NAME|FILE] [--cwd DIR]  the window
tzp skin[!] ...                          sizes and places of its panels (tzp skin help; ! : closes what still runs)
tzp emacs start|stop|status              the Emacs without a window that runs the intents
tzp intent[!] ID [name=value ...]        an intent here, its answer as JSON (! : one that discards)
tzp table ID [name=value ...]            an intent's answer in VisiData, in this terminal
tzp table xipe:functions|xipe:rows|xipe:classes|xipe:METHOD [name=value ...]   Xipe Totec's tables
tzp xipe [LINE]                          a line to Xipe Totec as it is; none: the dialogue, in this terminal
tzp selection [PANEL]                    the text selected in a terminal of the window, as it is
tzp paste [PANEL]                        stdin pasted there; no panel: the terminal you are in, or came from
tzp book ID OUT                          an intent's answer as a run book (its result.book), to look at and then run
tzp tail NAME PATH [--key FIELD]         a JSON-lines file (or the newest of a directory) as events record:NAME/<FIELD's value>
tzp listen TOPIC ...                     what the bus tells, a line each
tzp VERB ...                             any verb of the running window (tzp verbs)"""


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


def the_intent(ident):
    it = intents.load().get(ident)
    if not it:
        raise BusError("no intent %s" % ident)
    return it


def table(args):
    ident = args.get("id", "")
    if not ident.startswith("xipe:") and not (the_intent(ident).get("result") or {}).get("table"):
        raise BusError("%s declares no table" % ident)
    with tempfile.TemporaryDirectory(prefix="tzp-") as d:
        p = os.path.join(d, re.sub(r"[^A-Za-z0-9._-]", "_", ident) + ".tzp")
        with open(p, "w", encoding="utf-8") as h:
            json.dump({"id": ident, "params": args["params"], "cwd": os.getcwd()}, h)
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


def main(argv):
    if not argv or argv[0] in ("-h", "--help", "help"):
        return print(HELP)
    cmd, rest = argv[0], argv[1:]
    if cmd == "window":
        from . import window
        return window.main(option(rest, "--skin", "default"), os.path.abspath(option(rest, "--cwd", ".")))
    if cmd == "emacs":
        return emacs(rest[0] if rest else "status")
    if cmd == "xipe":
        if not rest:
            return talk()
        said, ok = Xipe().line(rest[0] if len(rest) == 1 else shlex.join(rest))
        print(said.rstrip("\n"))
        return 0 if ok else 1
    if cmd in ("selection", "paste"):
        a = lines.parse(shlex.join([cmd] + rest))[1]
        if cmd == "paste":
            a.setdefault("text", sys.stdin.buffer.read().decode("utf-8", "replace"))
        got = Remote().ask(cmd, **{"from": os.environ.get("TZP_PANEL")}, **a)
        if cmd == "selection":
            sys.stdout.write(got)
        return
    if cmd == "tail":
        return tail(rest)
    if cmd == "listen":
        r = Remote()
        r.ask("subscribe", topics=rest or ["*"])
        for topic, data in r.events():
            print(json.dumps({"topic": topic, "data": data}, ensure_ascii=False), flush=True)
        return
    if cmd == "book":
        if len(rest) != 2:
            raise BusError("tzp book ID OUT")
        it = the_intent(rest[0])
        spec = (it.get("result") or {}).get("book")
        if not spec:
            raise BusError("%s declares no book" % it["id"])
        if os.path.exists(rest[1]):
            raise BusError("%s is there already" % rest[1])
        doc = book.load(os.path.join(intents.tezcatl_home(), "tasks/run", spec["template"] + ".json"))
        n = book.add_answer(doc, spec, intents.run(it, {}))
        book.save(doc, rest[1])
        return show("%d rows in %s" % (n, rest[1]))
    verb, args = lines.parse(shlex.join(argv))
    if verb == "intent":
        return show(intents.run(the_intent(args.get("id", "")), args["params"], confirmed=args.get("confirm") is True))
    if verb == "table":
        return table(args)
    if verb in ("open", "run", "spawn"):
        args.setdefault("cwd", os.getcwd())
    if verb in ("shot",) and not args.get("path") and rest:
        args["path"] = rest[0]
    if args.get("path"):
        args["path"] = os.path.abspath(args["path"])
    show(Remote().ask(verb, **args))


if __name__ == "__main__":
    try:
        sys.exit(main(sys.argv[1:]))
    except BusError as e:
        print("! %s" % e, file=sys.stderr)
        sys.exit(1)
    except KeyboardInterrupt:
        sys.exit(130)
