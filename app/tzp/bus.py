"""The other end of the bus (bus/, in Elixir): JSON lines over a Unix socket. What can be asked: bus/lib/verbs.ex."""
import base64
import json
import os
import socket
import subprocess
import time

APP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


class BusError(Exception):
    """said to the asker as it is"""


def socket_path():
    if os.environ.get("TZP_SOCKET"):
        return os.environ["TZP_SOCKET"]
    run = os.environ.get("XDG_RUNTIME_DIR")
    if not run:
        raise BusError("no XDG_RUNTIME_DIR (and no TZP_SOCKET): no private place for the socket")
    return os.path.join(run, "tezcatlipoca", "bus.sock")


def need(args, key):
    v = args.get(key)
    if v is None or v == "":
        raise BusError('"%s" is needed' % key)
    return v


def child_env():
    """what a program in a panel (or the bus) gets: the environment the person had, not the one the Nix package made for GTK"""
    env = dict(os.environ)
    if env.get("TZP_ENV_BEFORE"):
        was = base64.b64decode(env["TZP_ENV_BEFORE"]).decode("utf-8", "surrogateescape")
        env = dict(kv.split("=", 1) for kv in was.split("\0") if "=" in kv)
    for k in ("TZP_PATH", "TZP_BIN", "TZP_PYTHON", "TZP_EMACS_BIN", "TZP_ELIXIR"):
        if os.environ.get(k):
            env[k] = os.environ[k]
    env["PATH"] = ":".join(p for p in (env.get("TZP_BIN") or os.path.join(APP, "bin"), env.get("PATH"), env.get("TZP_PATH")) if p)
    return env


def connect(path):
    s = socket.socket(socket.AF_UNIX)
    try:
        s.connect(path)
        return s
    except (FileNotFoundError, ConnectionRefusedError):
        s.close()
        return None


def start(path):
    """the bus, by itself: it goes on when the one who started it ends"""
    state = os.path.join(os.environ.get("XDG_STATE_HOME") or os.path.expanduser("~/.local/state"), "tezcatlipoca")
    os.makedirs(state, exist_ok=True)
    log = os.path.join(state, "bus.log")
    with open(log, "wb") as out:
        p = subprocess.Popen([os.path.join(APP, "bin/tzp-bus")], env=dict(child_env(), TZP_SOCKET=path, TZP_APP=APP, TZP_ERL_LIBS=os.environ.get("TZP_ERL_LIBS", "")), cwd="/",
                             stdin=subprocess.DEVNULL, stdout=out, stderr=out, start_new_session=True)
    till = time.monotonic() + 30
    while time.monotonic() < till:
        s = connect(path)
        if s:
            return s
        if p.poll() is not None:
            s = connect(path)           # another one was faster
            if s:
                return s
            break
        time.sleep(0.03)
    with open(log, encoding="utf-8", errors="replace") as h:
        raise BusError("the bus did not start: %s" % (h.read().strip()[-600:] or log))


class Remote:
    def __init__(self, path=None, begin=True):
        path = path or socket_path()
        self.sock = connect(path) or (start(path) if begin else None)
        if self.sock is None:
            raise BusError("no bus is running (%s)" % path)
        self.file = self.sock.makefile("r", encoding="utf-8", newline="\n")
        self.n = 0

    def send(self, msg):
        self.sock.sendall((json.dumps(msg, ensure_ascii=False) + "\n").encode())

    def ask(self, verb, **args):
        self.n += 1
        self.send({"id": self.n, "verb": verb, "args": args})
        for line in self.file:
            msg = json.loads(line)
            if msg.get("id") == self.n and "ok" in msg:
                if msg["ok"]:
                    return msg.get("result")
                raise BusError(msg.get("error"))
        raise BusError("the bus ended before it answered")

    def events(self):
        for line in self.file:
            msg = json.loads(line)
            if "topic" in msg:
                yield msg["topic"], msg["data"]

    def close(self):
        self.file.close()
        self.sock.close()
