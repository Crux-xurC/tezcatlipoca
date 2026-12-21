"""VisiData showing an intent's answer (vd --config this FILE.tzp). The keys the intent declares (result.table.keys) are
Alt+<key> here, since VisiData's own keys stay as they are; Enter goes to the row's file. Alt+? says them."""
import difflib
import json
import os
import subprocess

from visidata import Column, ItemColumn, Sheet, TextSheet, VisiData, vd

from tzp import intents, tzp_sheets, xipe_sheets
from tzp.bus import BusError, Remote


def near(path, cwd):
    if not isinstance(path, str) or not path.startswith(cwd.rstrip("/") + "/"):
        return path
    return os.path.relpath(path, cwd)


vd.options.motd_url = ""      # nothing is fetched from outside to show a table


@VisiData.api
def domotd(vd):
    """no message of the day"""


class TzpSheet(Sheet):
    rowtype = "rows"

    def iterload(self):
        with self.source.open(encoding="utf-8") as h:
            self.ask = json.load(h)
        yield from self.answer()

    def answer(self):
        self.intents = intents.load()
        self.spec = self.intents[self.ask["id"]]["result"]["table"]
        rows = intents.run(self.ask["id"], self.ask["params"], self.ask["cwd"])
        if self.spec.get("from"):
            rows = rows[self.spec["from"]]
        self.columns = []
        for c in self.spec["columns"]:
            name, key = c.get("label", c["key"]), c["key"]
            link = self.spec.get("link")
            if key == (link if isinstance(link, str) else (link or {}).get("path")):
                # shown from the directory asked in, so a narrow panel does not cut the file's name; the row keeps it whole
                self.addColumn(Column(name, getter=lambda col, row, k=key: near(row.get(k), self.ask["cwd"])))
            else:
                self.addColumn(ItemColumn(name, key))
        yield from rows

    def params(self, a, row):
        return {p: row.get(k, "") for p, k in (a.get("params") or {}).items()}

    def call(self, ident, params, confirmed=False):
        return intents.run(ident, params, self.ask["cwd"], confirmed)

    def press(self, k):
        if k == "Enter":
            k = self.spec.get("enter")
            if not k:
                return self.go(self.cursorRow)
        a = self.spec["keys"].get(k)
        if not a:
            vd.fail("no key %s here: %s" % (k, " ".join(self.spec.get("keys", {}))))
        row = self.cursorRow
        try:
            if a.get("table"):
                return vd.push(sub(self, a["table"], self.params(a, row)))
            if a.get("diff"):
                return self.diff(a["diff"], row)
            if not a.get("intent"):
                vd.fail("the key %s is for tezcatl's pages" % k)
            params, rows = None, [row]
            if a.get("ask"):
                text = vd.input(a["ask"] + ": ")
                params = {**self.params(a, row), a["param"]: text}
            elif a.get("params") and self.nSelectedRows:
                rows = list(self.selectedRows)
            if a.get("confirm"):
                vd.confirm("%s %d row(s), not to be had back? " % (a["confirm"], len(rows)))
            for r in rows:
                self.call(a["intent"], params or self.params(a, r), bool(a.get("confirm")))
            vd.status("%s: %d ok" % (a["intent"], len(rows)))
        except BusError as e:
            vd.warning(str(e))
        self.again()

    def again(self):
        self.clearSelected()
        self.rows = list(self.answer())

    def go(self, row):
        link = self.spec.get("link")
        if not link:
            vd.fail("a row here names no file")
        key, line = (link, None) if isinstance(link, str) else (link.get("path"), row.get(link.get("line") or ""))
        try:
            Remote().ask("open", place=str(row[key]) + (":%s" % line if line else ""), cwd=self.ask["cwd"])
        except BusError as e:
            vd.fail(str(e))

    def diff(self, a, row):
        old = self.call(a["intent"], self.params(a, row))
        if not isinstance(old, str) or a.get("against") not in row:
            vd.fail("this diff is for tezcatl's pages")
        if os.path.isfile(old):
            with open(old, encoding="utf-8", errors="replace") as h:
                old = h.read()
        with open(row[a["against"]], encoding="utf-8", errors="replace") as h:
            new = h.read()
        lines = difflib.unified_diff(old.splitlines(), new.splitlines(), "before", "now", lineterm="")
        vd.push(TextSheet("diff", source=list(lines) or ["(no difference)"]))

    def keys(self):
        vd.push(TextSheet("keys", source=["Alt+%s  %s" % (k, a.get("intent") or a.get("table") or (a.get("diff") or {}).get("intent"))
                                          for k, a in self.spec.get("keys", {}).items()]))


class SubSheet(TzpSheet):
    def iterload(self):
        yield from self.answer()


def sub(parent, ident, params):
    s = SubSheet(ident, source=parent.source)
    s.ask = {"id": ident, "params": params, "cwd": parent.ask["cwd"]}
    return s


@VisiData.api
def open_tzp(vd, p):
    vd.statuses.clear()         # the notices of the start would lie over the rows (Ctrl+P has them)
    with p.open(encoding="utf-8") as h:
        ask = json.load(h)
    if ask["id"].startswith("xipe:"):
        return xipe_sheets.sheet(ask, p)
    if ask["id"].startswith(("tzp:", "witness:", "grid:")):
        return tzp_sheets.sheet(ask, p)
    return TzpSheet(p.base_stem, source=p)


# every key an intent declares, once; which of them this table has is looked up when one is pressed
try:
    declared = intents.load()
except BusError:            # Xipe Totec's tables need none of tezcatl's files
    declared = {}
for k in sorted({k for it in declared.values() for k in ((it.get("result") or {}).get("table") or {}).get("keys", {})}):
    TzpSheet.addCommand("Alt+" + k, "tzp-key-" + k, "press(%r)" % k, "the intent's key " + k)
TzpSheet.addCommand("Enter", "tzp-enter", "press('Enter')", "the row's file, or the intent's enter")
TzpSheet.addCommand("Alt+?", "tzp-keys", "keys()", "the intent's keys")
TzpSheet.addCommand("Ctrl+R", "tzp-again", "again()", "ask again")
