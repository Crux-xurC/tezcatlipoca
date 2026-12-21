"""The window's own tables in VisiData (loaded by visidata/tzp_vd.py): tzp:panels, every panel the window has or can have, and
tzp:verbs, the dictionary of what the bus takes now. A key on a row becomes a line of the bus (said in the status line), so
what can be done here can also be typed: the table only spares remembering it.

tzp:panels   Enter  go there (unfolded first; a kind not in the skin is added where you are)
             Alt+f  fold / unfold        Alt+a  add it at a place asked (1,2,2; empty: the line here)
             Alt+d  close it (after a yes)         Alt+h  hide / show (out of the window, what runs goes on)
             Alt+s  stop what runs in it: halt (after a yes; Alt+d closes it then)
             e on its place  moved there (skin move; a kind not in the skin: added there)
tzp:verbs    Enter  the verb (or the line) into the window's input line, to be finished there
witness:WORK the steps of a witness work (tzp work WORK lays it out): Enter its target's terminal, Alt+d/x/w/o a status
grid:FILE    the objects of a grid (tzp grid canvas): Enter the editor at the object, Alt+d it taken away; read again by itself
Ctrl+R asks again; Alt+? says the keys."""
import os
import shlex
import threading

from visidata import ItemColumn, Sheet, TextSheet, vd

from .bus import BusError, Remote

WIDTHS = {"panel": 14, "doc": 48, "place": 7, "state": 16, "what": 22, "n": 3, "mark": 4, "target": 12, "msg": 40,
          "id": 5, "name": 16, "col": 4, "row": 4, "cols": 5, "rows": 5, "text": 40}


def doc_of(it):
    """an intent's words for people, whichever key it keeps them in"""
    for k in ("doc", "label", "title", "description"):
        if isinstance(it.get(k), str):
            return " ".join(it[k].split())
    return ""


class Said(ItemColumn):
    """a column whose cell, edited, is said to the window: the sheet's edited(row, column name, the new value)"""
    def putValue(self, row, value):
        self.sheet.edited(row, self.expr, str(value).strip())


class TzpOwn(Sheet):
    rowtype = "rows"
    fields = []
    said = []
    keys_said = ["Ctrl+R  ask again"]

    def iterload(self):
        yield from self.answer()

    def answer(self):
        r = Remote()
        try:
            rows = self.fetch(r)
        finally:
            r.close()
        self.columns = []
        for f in self.fields:
            self.addColumn((Said if f in self.said else ItemColumn)(f, f, width=WIDTHS.get(f)))
        return rows

    def again(self):
        at = self.cursorRowIndex
        self.clearSelected()
        try:
            self.rows = list(self.answer())
        except BusError as e:
            vd.fail(str(e))
        self.cursorRowIndex = min(at, max(0, len(self.rows) - 1))

    def line(self, text, quiet=False):
        """a line of the bus, as typed in the window's line; said in the status line"""
        try:
            got = Remote().ask("line", text=text)
        except BusError as e:
            vd.fail("%s: %s" % (text, e))
        if not quiet:
            vd.status("%s  -> %s" % (text, got if isinstance(got, str) else "ok"))
        return got

    def keys(self):
        vd.push(TextSheet("keys", source=self.keys_said))


class Panels(TzpOwn):
    fields = ["panel", "state", "place", "doc", "what"]
    said = ["place"]
    keys_said = ["Enter  go there (unfolded first; a kind not in the skin is added where you are)", "Alt+f  fold / unfold",
                 "Alt+a  add it at a place (1,2,2: line, order, part; empty: the line here)", "Alt+d  close it (after a yes)",
                 "Alt+h  hide it / show it again (out of the window; what runs in it goes on)", "Alt+s  stop what runs in it (after a yes)",
                 "e on its place  moved there, what runs in it going on (skin move); a kind not in the skin is added there",
                 "Ctrl+R  ask again"]

    def edited(self, row, name, value):
        at = value.replace(" ", ",")
        if not at or at == row["place"]:
            return
        if row["in"] and row["state"].startswith("hidden"):
            self.line("skin show %s %s" % (row["panel"], at))
        elif row["in"]:
            self.line("skin move %s %s" % (row["panel"], at))
        else:
            self.line("skin add %s %s" % (at, row["kind"]))
        self.again()

    def fetch(self, r):
        kinds = r.ask("catalogue") or {}
        have = r.ask("panels") or {}
        rows = []
        for i, p in have.items():
            k = i if i in kinds else i.rstrip("0123456789")
            spec = kinds.get(k) or {}
            state = "hidden" if p.get("hidden") else "folded" if p.get("fold") else "open"
            if p.get("kind") == "term":
                state += ", runs" if p.get("pid") else ", ended"
            elif p.get("kind") == "later":
                state += ", not yet"
            rows.append({"panel": i, "kind": k, "doc": spec.get("doc", ""), "place": p.get("place", ""), "state": state,
                         "what": " ".join(spec.get("cmd") or []) or ("picture" if "scene" in spec else "shell"), "in": True})
        for k, spec in sorted(kinds.items()):
            if k in have:
                continue
            many = not spec.get("once")
            if not many and any(row["kind"] == k for row in rows):
                continue
            rows.append({"panel": k, "kind": k, "doc": spec.get("doc", ""), "place": "-", "state": "addable" + (" (more)" if many and any(row["kind"] == k for row in rows) else ""),
                         "what": " ".join(spec.get("cmd") or []) or ("picture" if "scene" in spec else "shell"), "in": False})
        return rows

    def enter(self):
        row = self.cursorRow
        if row["in"]:
            self.line("focus %s" % row["panel"])
        else:
            self.line("skin add %s" % row["kind"])
        self.again()

    def fold(self):
        row = self.cursorRow
        if not row["in"]:
            vd.fail("%s is not in the skin (Enter or Alt+a adds it)" % row["panel"])
        self.line("skin %s %s" % ("unfold" if row["state"].startswith("folded") else "fold", row["panel"]))
        self.again()

    def add(self):
        row = self.cursorRow
        at = vd.input("%s at (line order part, e.g. 1,2,2; empty: the line here): " % row["kind"]).strip()
        self.line("skin add %s%s" % (at.replace(" ", ",") + " " if at else "", row["kind"]))
        self.again()

    def hide(self):
        row = self.cursorRow
        if not row["in"]:
            vd.fail("%s is not in the skin (Enter or Alt+a adds it)" % row["panel"])
        self.line("skin %s %s" % ("show" if row["state"].startswith("hidden") else "hide", row["panel"]))
        self.again()

    def stop(self):
        row = self.cursorRow
        if not row["in"] or "runs" not in row["state"]:
            vd.fail("nothing runs in %s" % row["panel"])
        vd.confirm("stop what runs in %s (%s)? " % (row["panel"], row["what"]))
        self.line("halt %s" % row["panel"])
        self.again()

    def close(self):
        row = self.cursorRow
        if not row["in"]:
            vd.fail("%s is not in the skin" % row["panel"])
        vd.confirm("close %s (what runs in it ends)? " % row["panel"])
        self.line("skin del %s" % row["panel"])
        self.again()


class Verbs(TzpOwn):
    fields = ["what", "doc", "by"]
    keys_said = ["Enter  into the window's input line, to be finished there", "Ctrl+R  ask again"]

    def fetch(self, r):
        rows = [{"what": v, "doc": " ".join(str(d).split()), "by": "bus/window", "line": v + " "} for v, d in sorted((r.ask("verbs") or {}).items())]
        help_ = r.ask("line", text="skin help") or ""
        for part in help_.split("  (")[0].removeprefix("skin ").split(" | "):
            part = part.strip()
            if part:
                rows.append({"what": "skin " + part, "doc": "", "by": "skin", "line": "skin " + part.split()[0] + " "})
        try:
            for i, it in sorted((r.ask("intents") or {}).items()):
                table = bool(((it.get("result") or {}).get("table")))
                rows.append({"what": ("table " if table else "intent ") + i, "doc": doc_of(it), "by": "intent", "line": ("table " if table else "intent ") + i})
        except BusError:
            pass            # no tezcatl's files: no intents
        return rows

    def enter(self):
        try:
            Remote().ask("prompt", text=self.cursorRow["line"])
        except BusError as e:
            vd.fail(str(e))
        vd.status("in the line: " + shlex.quote(self.cursorRow["line"]))


KINDS = {"tzp:panels": Panels, "tzp:verbs": Verbs}


def sheet(ask, source):
    cls = KINDS.get(ask["id"]) or KINDS.get(ask["id"].split(":", 1)[0] if ask["id"].startswith(("witness:", "grid:")) else "")
    if not cls:
        raise BusError("no table %s (tzp:panels, tzp:verbs, witness:<work>, grid:<file>)" % ask["id"])
    s = cls(ask["id"], source=source)
    s.ask = ask
    return s


for cls, key, name, call in [
        (TzpOwn, "Ctrl+R", "tzp-own-again", "again()"), (TzpOwn, "Alt+?", "tzp-own-keys", "keys()"),
        (Panels, "Enter", "tzp-panels-go", "enter()"), (Panels, "Alt+f", "tzp-panels-fold", "fold()"),
        (Panels, "Alt+a", "tzp-panels-add", "add()"), (Panels, "Alt+d", "tzp-panels-close", "close()"),
        (Panels, "Alt+h", "tzp-panels-hide", "hide()"), (Panels, "Alt+s", "tzp-panels-stop", "stop()"),
        (Verbs, "Enter", "tzp-verbs-prompt", "enter()")]:
    cls.addCommand(key, name, "sheet." + call, name, replay=False)


# -- a witness work: its steps, the status keys of witness tui's ①, its targets as panels of the skin -----------------

MARKS = {"todo": "○", "doing": "◐", "done": "●", "stopped": "⊘"}


def locate(work):
    """witness locate WORK, as JSON"""
    import json
    import subprocess
    try:
        r = subprocess.run(["witness", "locate", work], capture_output=True, text=True, timeout=60)
    except FileNotFoundError:
        raise BusError("witness is not on PATH")
    if r.returncode:
        raise BusError((r.stderr or r.stdout).strip() or "witness locate failed")
    return json.loads(r.stdout)


def safe(name):
    """a name as a panel's id may have it: letters, digits, _ -"""
    import re
    return re.sub(r"[^A-Za-z0-9_-]", "_", name)


def panel_of(work, target):
    """a target's panel, of its work: works side by side have panels of their own"""
    return "w-%s-%s" % (safe(work), safe(target))


def flow_of(work):
    return "flow-" + safe(work)


def witness_panel(work, place="new"):
    """witness tui of one work in a panel of its own (witness-WORK): as many works, as many panels"""
    name = locate(work)["work"]
    got = Remote().ask("panel", spec={"id": "witness-" + safe(name), "cmd": ["witness", "tui", work],
                                      "doc": "witness: the flow window of " + name}, place=place)
    Remote().ask("focus", panel=got["id"])
    return "%s: witness tui at %s" % (name, got["place"])


def lay_out(work, place="new"):
    """the work in the skin: its flow table, and a panel a target (only the first step's open), each folded but one"""
    loc = locate(work)
    steps = loc["steps"]
    if not steps:
        raise BusError("%s has no steps" % loc["work"])
    now = next((s for s in steps if s.get("status") != "done"), steps[0])
    r = Remote()
    try:
        name = loc["work"]
        got = r.ask("panel", spec={"id": flow_of(name), "cmd": ["tzp", "table", "witness:" + work], "doc": "witness: the steps of " + loc["work"],
                                   "ratio": 2}, place=place)
        line = got["place"].split(",")[0]
        names = {s["target"]: s["msg"] for s in reversed(steps)}
        for t, it in sorted(loc["targets"].items()):
            r.ask("panel", spec={"id": panel_of(name, t), "cmd": it["cmd"], "doc": "%s: %s" % (t, names.get(t, "")), "ratio": 3,
                                 **({} if t == now["target"] else {"fold": True})}, place=line)
        r.ask("focus", panel=flow_of(name))
    finally:
        r.close()
    return "%s: the flow and %d targets on line %s (step %s, %s)" % (loc["work"], len(loc["targets"]), line, now["n"], now["target"])


class Flow(TzpOwn):
    fields = ["n", "mark", "target", "msg", "next"]
    keys_said = ["Enter  its target's terminal (the work's other targets folded)", "Alt+d done  Alt+x stopped  Alt+w doing  Alt+o todo: "
                 "written by witness flow, then to the step it leads to", "Ctrl+R  ask again"]

    def fetch(self, r):
        self.work = self.ask["id"].split(":", 1)[1]
        loc = locate(self.work)
        self.name = loc["work"]
        self.targets = sorted(loc["targets"])
        return [{"n": s["n"], "mark": MARKS.get(s.get("status"), "?"), "target": s["target"], "msg": s["msg"],
                 "next": " ".join("%s→%s" % kv for kv in sorted((s.get("next") or {}).items())), "status": s.get("status")} for s in loc["steps"]]

    def show(self, target):
        """its panel open and there; the other targets of the work folded"""
        for t in self.targets:
            if t != target:
                try:
                    Remote().ask("line", text="skin fold %s" % panel_of(self.name, t))
                except BusError:
                    pass        # closed by the person: nothing to fold
        self.line("focus %s" % panel_of(self.name, target), quiet=True)

    def enter(self):
        self.show(self.cursorRow["target"])

    def status(self, status):
        import json
        import subprocess
        row = self.cursorRow
        r = subprocess.run(["witness", "flow", self.work, str(row["n"]), status], capture_output=True, text=True, timeout=60)
        if r.returncode:
            vd.fail((r.stderr or r.stdout).strip())
        said = json.loads(r.stdout.strip().splitlines()[-1])
        self.again()
        for i, x in enumerate(self.rows):
            if x["n"] == said["next"]:
                self.cursorRowIndex = i
        vd.status("step %s %s%s -> step %s" % (row["n"], status, "" if said.get("sent") else " (not sent: witness is not running)", said["next"]))
        if said["next"] != row["n"]:
            self.show(self.cursorRow["target"])


KINDS["witness"] = Flow


for cls, key, name, call in [
        (Flow, "Enter", "tzp-flow-go", "enter()"), (Flow, "Alt+d", "tzp-flow-done", "status('done')"),
        (Flow, "Alt+x", "tzp-flow-stopped", "status('stopped')"), (Flow, "Alt+w", "tzp-flow-doing", "status('doing')"),
        (Flow, "Alt+o", "tzp-flow-todo", "status('todo')")]:
    cls.addCommand(key, name, "sheet." + call, name, replay=False)


# -- the objects of a grid: rectangles of cells grouped in an editor (tzp group), a JSON line each ---------------------

class Objects(TzpOwn):
    fields = ["id", "name", "col", "row", "cols", "rows", "text"]
    keys_said = ["Enter  the editor there, its cursor on the object's first cell", "Alt+d  the object taken away",
                 "read again by itself when the bus says an object changed (grid/objects); Ctrl+R  ask again"]

    def fetch(self, r):
        import json
        self.path = os.path.abspath(os.path.join(self.ask.get("cwd") or os.getcwd(), os.path.expanduser(self.ask["id"].split(":", 1)[1])))
        if not getattr(self, "following", False):
            self.following = True
            threading.Thread(target=self.follow, daemon=True).start()
        rows = []
        try:
            with open(self.path, encoding="utf-8") as f:
                for line in f:
                    try:
                        o = json.loads(line)
                    except ValueError:
                        continue
                    if isinstance(o, dict):
                        rows.append(dict(o, text=str(o.get("text") or "").replace("\n", "⏎")))
        except FileNotFoundError:
            pass
        return rows

    def follow(self):
        """read again when the bus says this file changed; a bus gone: tried again a little later"""
        import time
        while True:
            try:
                r = Remote()
                r.ask("subscribe", topics=["grid/objects"])
                for topic, data in r.events():
                    if isinstance(data, dict) and data.get("path") == self.path:
                        self.again()
                        if data.get("change") == "group":
                            self.cursorRowIndex = max(0, len(self.rows) - 1)
                        vd.status("%s: %s %s" % (os.path.basename(self.path), data.get("change"), data.get("id")))
            except Exception:
                pass
            time.sleep(2)

    def enter(self):
        o = self.cursorRow
        if not o.get("panel"):
            vd.fail("%s: no panel said where it was grouped" % o.get("id"))
        try:
            Remote().ask("focus", panel=o["panel"])
            Remote().ask("send", to=o["panel"], text="\x1b:normal! %dG%d|" % (o["row"], o["col"]))
        except BusError as e:
            vd.fail(str(e))

    def ungroup(self):
        o = self.cursorRow
        try:
            Remote().ask("ungroup", objects=self.path, id=o["id"])
        except BusError as e:
            vd.fail(str(e))
        self.again()


KINDS["grid"] = Objects

for cls, key, name, call in [(Objects, "Enter", "tzp-objects-go", "enter()"), (Objects, "Alt+d", "tzp-objects-ungroup", "ungroup()")]:
    cls.addCommand(key, name, "sheet." + call, name, replay=False)
