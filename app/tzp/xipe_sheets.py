"""Xipe Totec's tables in VisiData (loaded by visidata/tzp_vd.py): the functions, the calc rows, the classes waiting for
a person, and any answer that only reads. Enter opens the definition; Alt+? says a table's keys.

What an agent wrote (a reason) is shown as text and never acted on; a class is approved only by a person's key and a yes."""
import os

from visidata import ItemColumn, Sheet, TextSheet, asyncthread, vd

from . import xipe
from .bus import BusError, Remote


# what a person reads to decide is not cut at VisiData's 20 letters
WIDTHS = {"label": 28, "reason": 44, "sentence": 44, "path": 24}


def one_line(v):
    return " ".join(str(v).split())


class XipeSheet(Sheet):
    rowtype = "rows"
    fields = []
    keys_said = []

    def iterload(self):
        yield from self.answer()

    def answer(self):
        x = xipe.Xipe()
        try:
            self.root = x.project.get("root") or ""
            rows = self.fetch(x)
        finally:
            x.close()
        self.columns = []
        for f in self.fields or list(dict.fromkeys(k for r in rows for k in r)):
            self.addColumn(ItemColumn(f, f, width=WIDTHS.get(f)))
        return rows

    def again(self):
        at = self.cursorRowIndex
        self.clearSelected()
        self.rows = list(self.answer())
        self.cursorRowIndex = min(at, max(0, len(self.rows) - 1))

    def retry(self):
        try:
            self.again()
        except BusError as e:
            vd.fail(str(e))

    def chosen(self):
        rows = list(self.selectedRows) if self.nSelectedRows else [self.cursorRow] if self.rows else []
        return rows or vd.fail("no row")

    @asyncthread
    def do(self, what):
        """what(connection) -> a word to say; then the table again"""
        try:
            x = xipe.Xipe()
            try:
                said = what(x)
            finally:
                x.close()
            self.again()
            vd.status(said)
        except BusError as e:
            vd.warning(str(e))

    def evaluate(self, method, params):
        def what(x):
            got = x.evaluate(method, params) or {}
            for n in got.get("not_run") or []:
                vd.warning("not evaluated: " + one_line(n.get("reason")))
            return "%d evaluated" % len(got.get("results") or [])
        vd.status("evaluating ...")
        self.do(what)

    def ask_args(self, label, count, old=()):
        out = []
        for i in range(count):
            v = vd.input("%s  argument %d of %d: " % (label, i + 1, count), value=old[i] if i < len(old) else "")
            if not v.strip():
                vd.fail("an argument is an expression of the language; none was given")
            out.append(v)
        return out

    def go(self):
        row = self.cursorRow
        if not row.get("path"):
            vd.fail("this row has no place in a file")
        try:
            Remote().ask("open", place=os.path.join(self.root, row["path"]) + (":%d" % row["line"] if row.get("line") else ""))
        except BusError as e:
            vd.fail(str(e))

    def keys(self):
        vd.push(TextSheet("keys", source=["Enter  open the definition", "Ctrl+R  ask again"] + self.keys_said))


class Classes(XipeSheet):
    """what waits for a person"""
    rowtype = "classes waiting"
    fields = ["label", "effect", "why", "reason", "rows", "path", "line"]
    keys_said = ["Alt+a  approve the class of the row, or of the rows selected: all or none"]

    def fetch(self, x):
        return xipe.class_rows(x.call("card/list")["cards"])

    def approve(self):
        rows = self.chosen()
        vd.confirm("approve %s? " % ", ".join("%s as %s" % (r["label"], r["effect"]) for r in rows))
        self.do(lambda x: "approved: " + ", ".join("%s %s" % (a["label"], a["effect"]) for a in xipe.approve(x, rows)))


class Rows(XipeSheet):
    rowtype = "calc rows"
    fields = ["sentence", "function", "state", "compare", "eval_count", "error"]
    keys_said = ["Alt+e  evaluate the row, or the rows selected", "Alt+i  change the row's arguments and evaluate it",
                 "Alt+x  remove the row, or the rows selected"]
    node = None

    def fetch(self, x):
        return [r for r in xipe.calc_rows(x.call("row/list")["rows"]) if self.node in (None, r.get("node"))]

    def eval_(self):
        self.evaluate("eval/run", {"call_ids": [r["id"] for r in self.chosen()]})

    def change(self):
        r = self.cursorRow
        self.evaluate("row/update", {"id": r["id"], "args": self.ask_args(r["label"], len(r["args"]), r["args"])})

    def remove(self):
        rows = self.chosen()
        vd.confirm("remove %d calc row(s)? " % len(rows))

        def what(x):
            for r in rows:
                x.call("row/remove", {"id": r["id"]})
            return "%d removed" % len(rows)
        self.do(what)


class Functions(XipeSheet):
    rowtype = "functions"
    fields = ["label", "effect", "effect_source", "rows", "path", "line"]
    keys_said = ["Alt+n  a new calc row of the function", "Alt+r  its calc rows",
                 "Alt+c  classify the function, or the functions selected: pure, reads or writes"]

    def fetch(self, x):
        return x.call("card/list")["cards"]

    def new(self):
        f = self.cursorRow
        count = f.get("anykey")
        if not isinstance(count, int):
            vd.fail("%s does not say how many arguments it takes: row/add in the dialogue" % f["label"])
        args = self.ask_args(f["label"], count)
        self.do(lambda x: "a row of %s: %s" % (f["label"], x.call("row/add", {"node": f["id"], "args": args})["id"]))

    def its_rows(self):
        s = Rows(self.cursorRow["label"], source=self.source)
        s.node = self.cursorRow["id"]
        vd.push(s)

    def classify(self):
        rows = self.chosen()
        e = vd.input("%s: pure, reads or writes? " % ", ".join(r["label"] for r in rows)).strip()
        if e not in ("pure", "reads", "writes"):
            vd.fail("pure, reads or writes")

        def what(x):
            for r in rows:
                x.call("effect/set", {"id": r["id"], "effect": e})
            return "%d %s" % (len(rows), e)
        self.do(what)


class Raw(XipeSheet):
    ask = None

    def fetch(self, x):
        return xipe.raw(x, self.ask["id"][5:], self.ask["params"])


KINDS = {"xipe:functions": Functions, "xipe:rows": Rows, "xipe:classes": Classes}


def sheet(ask, source):
    s = KINDS.get(ask["id"], Raw)(ask["id"], source=source)
    s.ask = ask
    return s


for cls, key, name, call in [
        (XipeSheet, "Enter", "xipe-open", "go()"), (XipeSheet, "Ctrl+R", "xipe-again", "retry()"), (XipeSheet, "Alt+?", "xipe-keys", "keys()"),
        (Classes, "Alt+a", "xipe-approve", "approve()"), (Rows, "Alt+e", "xipe-eval", "eval_()"), (Rows, "Alt+i", "xipe-change", "change()"),
        (Rows, "Alt+x", "xipe-remove", "remove()"), (Functions, "Alt+n", "xipe-new", "new()"), (Functions, "Alt+r", "xipe-rows", "its_rows()"),
        (Functions, "Alt+c", "xipe-classify", "classify()")]:
    cls.addCommand(key, name, "sheet." + call, name, replay=False)
