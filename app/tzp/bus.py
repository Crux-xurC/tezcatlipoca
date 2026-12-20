"""The bus: JSON lines over a Unix socket. One request a line, one answer a line.

  {"id": 1, "verb": "send", "args": {...}}   ->  {"id": 1, "ok": true, "result": ...} | {"id": 1, "ok": false, "error": "..."}
  {"verb": "subscribe", "args": {"topics": ["activity"]}}  -> from then on also {"topic": "...", "data": ...}

The bus carries; it reads no meaning into what it carries. What a verb does is its handler's. Handlers are called by
`dispatch(line, client)`, wherever the owner of the bus runs it (the window: GTK's main thread).
"""
import json
import os
import socket
import stat

LIMIT = 8 * 1024 * 1024     # one line


class BusError(Exception):
    """said to the asker as it is"""


def socket_path():
    if os.environ.get("TZP_SOCKET"):
        return os.environ["TZP_SOCKET"]
    run = os.environ.get("XDG_RUNTIME_DIR")
    if not run:
        raise BusError("no XDG_RUNTIME_DIR (and no TZP_SOCKET): no private place for the socket")
    return os.path.join(run, "tezcatlipoca", "bus.sock")


class Bus:
    def __init__(self):
        self.verbs = {}
        self.subscribers = {}      # client -> set of topics
        self.verb("subscribe", self._subscribe, "topics=[...]: hear these topics from now on")
        self.verb("publish", lambda a, c: self.publish(need(a, "topic"), a.get("data")), "topic, data: tell the subscribers")
        self.verb("verbs", lambda a, c: {k: v[1] for k, v in sorted(self.verbs.items())}, "what can be asked")

    def verb(self, name, handler, doc):
        """handler(args, client) -> result | Later"""
        self.verbs[name] = (handler, doc)

    def call(self, name, args=None, client=None):
        if name not in self.verbs:
            raise BusError('no verb "%s" (tzp verbs)' % name)
        return self.verbs[name][0](args or {}, client)

    def dispatch(self, line, client):
        rid = None
        try:
            msg = json.loads(line)
            if not isinstance(msg, dict) or not isinstance(msg.get("verb"), str):
                raise BusError('a request is {"verb": "...", "args": {...}}')
            rid = msg.get("id")
            args = msg.get("args") or {}
            if not isinstance(args, dict):
                raise BusError("args must be an object")
            result = self.call(msg["verb"], args, client)
        except json.JSONDecodeError as e:
            return client.send({"id": rid, "ok": False, "error": "not JSON: %s" % e})
        except (BusError, OSError, ValueError) as e:
            return client.send({"id": rid, "ok": False, "error": str(e)})
        if isinstance(result, Later):
            result.then(lambda ok, v: client.send({"id": rid, "ok": ok, ("result" if ok else "error"): v}))
        else:
            client.send({"id": rid, "ok": True, "result": result})

    def _subscribe(self, args, client):
        topics = args.get("topics")
        if not isinstance(topics, list) or not all(isinstance(t, str) for t in topics):
            raise BusError("topics must be a list of names")
        self.subscribers.setdefault(client, set()).update(topics)
        return sorted(self.subscribers[client])

    def publish(self, topic, data):
        n = 0
        for client, topics in list(self.subscribers.items()):
            if topic in topics or "*" in topics:
                client.send({"topic": topic, "data": data})
                n += 1
        return n

    def drop(self, client):
        self.subscribers.pop(client, None)


class Later:
    """an answer that comes when something ends"""

    def __init__(self):
        self._done, self._cb = None, None

    def then(self, cb):
        self._cb = cb
        if self._done:
            cb(*self._done)

    def settle(self, ok, value):
        if self._done is None:
            self._done = (ok, value)
            if self._cb:
                self._cb(ok, value)


def need(args, key):
    v = args.get(key)
    if v is None or v == "":
        raise BusError('"%s" is needed' % key)
    return v


def listen(path):
    """the window's listening socket, readable by its owner only; a second window is refused, a dead socket replaced"""
    d = os.path.dirname(path)
    os.makedirs(d, mode=0o700, exist_ok=True)
    st = os.stat(d)
    if st.st_uid != os.getuid() or st.st_mode & 0o077:
        raise BusError("%s must be yours alone (chmod 700)" % d)
    if os.path.lexists(path):
        if not stat.S_ISSOCK(os.lstat(path).st_mode):
            raise BusError("%s is there and is not a socket" % path)
        probe = socket.socket(socket.AF_UNIX)
        try:
            probe.connect(path)
            raise BusError("a window is already running (%s)" % path)
        except ConnectionRefusedError:
            os.unlink(path)
        finally:
            probe.close()
    s = socket.socket(socket.AF_UNIX)
    s.bind(path)
    os.chmod(path, 0o600)
    s.listen(16)
    return s


class Remote:
    """the other end: what the tzp command uses"""

    def __init__(self, path=None, timeout=None):
        path = path or socket_path()
        self.sock = socket.socket(socket.AF_UNIX)
        try:
            self.sock.connect(path)
        except (FileNotFoundError, ConnectionRefusedError):
            raise BusError("no window is running (%s): tzp window" % path)
        self.sock.settimeout(timeout)
        self.file = self.sock.makefile("r", encoding="utf-8", newline="\n")
        self.n = 0

    def ask(self, verb, **args):
        self.n += 1
        self.sock.sendall((json.dumps({"id": self.n, "verb": verb, "args": args}, ensure_ascii=False) + "\n").encode())
        for line in self.file:
            msg = json.loads(line)
            if msg.get("id") == self.n and "ok" in msg:
                if msg["ok"]:
                    return msg.get("result")
                raise BusError(msg.get("error"))
        raise BusError("the window closed before it answered")

    def events(self):
        for line in self.file:
            msg = json.loads(line)
            if "topic" in msg:
                yield msg["topic"], msg["data"]
