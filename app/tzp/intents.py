"""tezcatl's intents, asked of the bus, which runs them (bus/lib/intents.ex); and the Emacs without a window they run in."""
import os
import shutil

from .bus import BusError, Remote


def load():
    return Remote().ask("intents")


def run(ident, params, cwd, confirmed=False):
    return Remote().ask("intent", id=ident, params=params, cwd=cwd, confirm=confirmed)


def server():
    return os.environ.get("TZP_EMACS_SERVER", "tezcatlipoca")


def emacs_bin(name):
    d = os.environ.get("TZP_EMACS_BIN")
    p = os.path.join(d, name) if d else shutil.which(name)
    if not p or not os.path.exists(p):
        raise BusError("%s is not found (PATH, or TZP_EMACS_BIN=<its directory>)" % name)
    return p
