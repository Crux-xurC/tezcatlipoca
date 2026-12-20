"""activity.json, version 2: which events move which objects of a picture. Version 1 (tezcatl's activity_map) reads as
it is. What is new:

  "match": {"decision": "pass", "port": [25, 465]}   beside "when": the event's row must have these values (a list: one of them)
  "set": {"glyph": "x"}   names a word; a later rule's fly / text writes it as {glyph} (a rule may have set, effects or both)
  "group": "glyph"        of the rules with one group only the first that matches is applied (citlalpol.json's way)
  {"type": "fly", "text": "..", "path": "leg-in" | ["leg-in", "leg-out", "-leg-in"], "period_ms": 1200, "stop": true}
                          a text that travels once along the paths (- : backwards) and is gone; stop: ends with a red x
  "max_flying": 6         more at once are counted, not drawn
Pure: what an effect looks like is the panel's (picture.py)."""
import re

from .bus import BusError

EFFECTS = ["color", "stroke", "glow", "pulse", "blink", "show", "hide", "text", "rotate", "travel", "reset", "fly"]
ID = re.compile(r"[A-Za-z_][A-Za-z0-9_.:-]{0,127}\Z")
COLOR = re.compile(r"(#[0-9a-fA-F]{3,8}|[a-zA-Z]{3,20}|(rgb|hsl)a?\([0-9.,%\s]+\))\Z")


def paths(e):
    p = e.get("path")
    return [p] if isinstance(p, str) else (p or [])


def effect_error(e):
    if not isinstance(e, dict) or e.get("type") not in EFFECTS:
        return "no effect %r (%s)" % (e.get("type") if isinstance(e, dict) else e, ", ".join(EFFECTS))
    t = e["type"]
    if t != "fly" and not (isinstance(e.get("target"), str) and ID.match(e["target"])):
        return "target must be an id of the picture"
    if t in ("color", "stroke") and not (isinstance(e.get("value"), str) and COLOR.match(e["value"])):
        return t + " needs value, a colour"
    if e.get("color") is not None and not (isinstance(e["color"], str) and COLOR.match(e["color"])):
        return "color must be a colour"
    if t == "text" and e.get("value") is None or t == "fly" and not e.get("text"):
        return t + " needs its text"
    if t in ("travel", "fly"):
        ps = paths(e)
        if not ps or not all(isinstance(p, str) and ID.match(p.lstrip("-")) for p in ps):
            return t + " needs path: ids of paths"
    for k in ("period_ms", "for_ms", "deg", "width"):
        if e.get(k) is not None and (isinstance(e[k], bool) or not isinstance(e[k], (int, float))):
            return k + " must be a number"
    if (e.get("period_ms") or 1) <= 0:
        return "period_ms must be above 0"


def filled(e, words):
    key = {"fly": "text", "text": "value"}.get(e["type"])
    if not key or "{" not in str(e[key]):
        return e
    return {**e, key: re.sub(r"\{(\w+)\}", lambda m: str(words.get(m.group(1), m.group(0))), str(e[key]))}


class Rules:
    def __init__(self, doc):
        if not isinstance(doc, dict) or doc.get("version") not in (1, 2):
            raise BusError('activity.json: "version" must be 1 or 2')
        if not isinstance(doc.get("image"), str) or not doc["image"]:
            raise BusError('activity.json: "image" must be a path to an SVG')
        self.image, self.problems, self.rules = doc["image"], [], []
        self.max_flying = doc.get("max_flying", 6)
        for n, r in enumerate(doc.get("rules") or [], 1):
            if not isinstance(r, dict) or not isinstance(r.get("when"), str):
                self.problems.append("rule %d: when must be a pattern" % n)
                continue
            sets = r.get("set") or {}
            bad = [b for b in map(effect_error, r.get("effects") or ([] if sets else [None])) if b]
            if not isinstance(sets, dict):
                bad = ["set must be an object"]
            if not bad and not isinstance(r.get("match") or {}, dict):
                bad = ["match must be an object"]
            if bad:
                self.problems.append("rule %d (%s): %s" % (n, r["when"], bad[0]))
                continue
            pat = re.compile(".*".join(re.escape(p) for p in r["when"].split("*")), re.S)
            self.rules.append((pat, r.get("match") or {}, r.get("group"), sets, r.get("effects") or []))

    def effects(self, event):
        """the effects of an event {address, row}, in the order written"""
        addr, row, seen, out, words = event.get("address"), event.get("row"), set(), [], {}
        if not isinstance(addr, str):
            return out
        row = row if isinstance(row, dict) else {}
        for pat, match, group, sets, effects in self.rules:
            if group in seen and group is not None or not pat.fullmatch(addr):
                continue
            if all(row.get(k) in (v if isinstance(v, list) else [v]) for k, v in match.items()):
                words.update(sets)
                out += [filled(e, words) for e in effects]
                if group is not None:
                    seen.add(group)
        return out

    def ids(self):
        return sorted({i.lstrip("-") for *_, es in self.rules for e in es
                       for i in ([e["target"]] if "target" in e else []) + paths(e)})
