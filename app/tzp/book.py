"""run_table (tezcatl's D-run-table) without its panel: a book of lines sent one by one over the bus, the smallest id
with an empty status first. The books and templates are tezcatl's files as they are. A status records only facts: sent,
done (the wait went by with no key seen: not "it worked"), send-failed, skip, stop, or a key whose prefix a line of the
destination's output began with. Nothing else is read."""
import json
import os
import re
import tempfile

from .bus import BusError

FIXED = ["id", "input", "line", "wait", "auto", "status", "note"]
OWN = ["sent", "done", "send-failed", "skip", "stop"]
KEYS = {"err": ["! "]}
WAIT = 3.0


def load(path):
    with open(path, encoding="utf-8") as h:
        doc = json.load(h)
    cols = doc.get("columns") or []
    if cols[:len(FIXED)] != FIXED:
        raise BusError("%s: the columns begin %s" % (path, ", ".join(FIXED)))
    if len(set(cols)) != len(cols):
        raise BusError("%s: a column is there twice" % path)
    rows = []
    for r in doc.get("rows") or []:
        row = blank(doc)
        for i, v in enumerate(r[:len(cols)]):
            if v not in (None, ""):
                row[cols[i]] = str(v)
        rows.append(row)
    for i, row in enumerate(rows):
        row["id"] = row["id"] or str(i + 1)
    doc["rows"] = rows
    doc["keys"] = {k: ([p] if isinstance(p, str) else p) for k, p in {**KEYS, **(doc.get("keys") or {})}.items() if p}
    return doc


def blank(doc):
    d = doc.get("defaults") or {}
    return {c: str(d.get(c, "")) for c in doc["columns"]}


def save(doc, path):
    out = {k: v for k, v in doc.items() if k != "rows"}
    out["rows"] = [[r[c] for c in doc["columns"]] for r in doc["rows"]]
    d = os.path.dirname(os.path.abspath(path))
    fd, tmp = tempfile.mkstemp(dir=d, prefix=".book-")
    with os.fdopen(fd, "w", encoding="utf-8") as h:
        json.dump(out, h, ensure_ascii=False, indent=1)
        h.write("\n")
    os.replace(tmp, path)


def add_answer(doc, spec, answer):
    """the rows of an intent's answer (its result.book: {put: {column: key}}) after the book's own"""
    if not isinstance(answer, list):
        raise BusError("the answer is not a list of rows")
    for item in answer:
        row = blank(doc)
        row["id"] = str(1 + max([int(float(r["id"])) for r in doc["rows"] if number(r["id"])] or [0]))
        for col, key in spec["put"].items():
            if col not in doc["columns"][len(FIXED):]:
                raise BusError("not a variable column of the template: %s" % col)
            row[col] = re.sub(r"\s*[\r\n]+\s*", " ", str(item.get(key, "")))
        doc["rows"].append(row)
    return len(answer)


def number(s):
    try:
        return float(s) == float(s)
    except ValueError:
        return False


def order(row):
    return (0, float(row["id"]), "") if number(row["id"]) else (1, 0.0, row["id"])


def failed(status):
    return status.strip() not in ["", "sent", "done", "skip", "stop"]


def next_row(doc):
    """-> (row, None) | (row, id of the failure it is skipped for) | (None, None)"""
    todo = sorted((r for r in doc["rows"] if not r["status"].strip()), key=order)
    if not todo:
        return None, None
    row = todo[0]
    if row["auto"].strip().upper() == "F":
        for r in sorted(doc["rows"], key=order):
            if order(r) < order(row) and failed(r["status"]):
                return row, r["id"]
    return row, None


def expand(doc, row, quote=None):
    if not row["line"].strip():
        raise BusError("the line is empty")
    names = doc["columns"][len(FIXED):]
    return re.sub(r"\{([A-Za-z_][A-Za-z0-9_-]*)\}",
                  lambda m: (quote or str)(row[m.group(1)]) if m.group(1) in names else m.group(0), row["line"])


def wait_of(doc, row):
    v = row["wait"].strip() or str(doc.get("wait", WAIT))
    if not number(v) or float(v) < 0:
        raise BusError('the wait "%s" is not a number of seconds' % v)
    return float(v)


def match(keys, lines):
    for line in lines:
        for k, prefixes in keys.items():
            if any(line.startswith(p) for p in prefixes):
                return k, line
    return None
