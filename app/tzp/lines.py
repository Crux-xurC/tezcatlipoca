"""A command line of the bus: `<verb> word ... key=value ...`, the same in a run book's row, in the window's input line
and in the shell after `tzp`. Quotes as in a shell; nothing is expanded."""
import shlex

from .bus import BusError

# the words without a key, by position
WORDS = {
    "send": ["to", "text"], "open": ["place"], "focus": ["panel"], "close": ["panel"], "intent": ["id"],
    "table": ["id"], "read": ["panel"], "selection": ["panel"], "paste": ["panel"], "show": ["scene"], "shot": ["path"], "run": ["book"], "publish": ["topic", "data"],
}


def parse(line):
    verb, _, rest = line.strip().partition(" ")
    if verb == "xipe":          # what follows is Xipe Totec's, unread, its quotes too
        return "xipe", {"text": rest.strip()}
    try:
        words = shlex.split(line)
    except ValueError as e:
        raise BusError("%s: %s" % (e, line))
    if not words:
        raise BusError("an empty line")
    verb, args, places = words[0], {}, list(WORDS.get(words[0], []))
    params = {}
    if verb in ("skin", "skin!"):
        return "skin", {"words": words[1:], "force": verb == "skin!"}
    if verb == "intent!":
        verb, args["confirm"], places = "intent", True, ["id"]
    for w in words[1:]:
        k, eq, v = w.partition("=")
        if verb in ("intent", "table") and eq and "id" in args:
            params[k] = v
        elif places:
            args[places.pop(0)] = w
        elif eq and k.replace("_", "").isalnum():
            args[k] = v
        else:
            raise BusError('what is "%s" for? (%s)' % (w, line))
    if verb in ("intent", "table"):
        args["params"] = params
    return verb, args


def typed(text):
    """tezcatl's lead notation in a row to a terminal: ;e is Return, ;; a semicolon; the rest as it is"""
    out, i = [], 0
    while i < len(text):
        two = text[i:i + 2]
        if two in (";e", ";;"):
            out.append("\r" if two == ";e" else ";")
            i += 2
        else:
            out.append(text[i])
            i += 1
    return "".join(out)
