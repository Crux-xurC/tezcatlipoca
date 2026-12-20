"""Xipe Totec, asked directly: JSON-RPC over its WebSocket on the loopback (`xipe start`). No relay, no page.

A line typed goes as its `input` method, unread: what a line means is Xipe Totec's. The tables read only the fields of
its answers. Nothing here approves, classifies or evaluates by itself: that is a person's key in VisiData."""
import base64
import json
import os
import select
import socket
import struct
import urllib.parse

from .bus import BusError

MAX = 64 * 1024 * 1024


def url():
    """TZP_XIPE_URL, else the port of the session running, else XIPE_TOTEC_PORT, else 4200"""
    if os.environ.get("TZP_XIPE_URL"):
        return os.environ["TZP_XIPE_URL"]
    d = os.environ.get("XIPE_TOTEC_STATE_DIR") or os.path.join(
        os.environ.get("XDG_STATE_HOME") or os.path.expanduser("~/.local/state"), "xipe_totec")
    port = os.environ.get("XIPE_TOTEC_PORT", "4200")
    try:
        with open(os.path.join(d, "session.json"), encoding="utf-8") as h:
            port = json.load(h)["port"]
    except (OSError, ValueError, KeyError, TypeError):
        pass
    return "ws://127.0.0.1:%s/" % port


class WebSocket:
    """a text WebSocket client, for the loopback only"""

    def __init__(self, address, timeout=10):
        u = urllib.parse.urlsplit(address)
        if u.scheme != "ws" or u.hostname not in ("127.0.0.1", "localhost", "::1"):
            raise BusError("Xipe Totec is on this machine only (ws://127.0.0.1:<port>/): %s" % address)
        try:
            self.sock = socket.create_connection((u.hostname, u.port or 80), timeout)
        except OSError:
            raise BusError("no Xipe Totec at %s: xipe start" % address)
        key = base64.b64encode(os.urandom(16)).decode()
        self.sock.sendall(("GET %s HTTP/1.1\r\nHost: %s\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
                           "Sec-WebSocket-Key: %s\r\nSec-WebSocket-Version: 13\r\n\r\n" % (u.path or "/", u.netloc, key)).encode())
        self.buf = b""
        while b"\r\n\r\n" not in self.buf:
            if len(self.buf) > 65536:
                raise BusError("not a WebSocket at %s" % address)
            self.buf += self.some()
        head, self.buf = self.buf.split(b"\r\n\r\n", 1)
        if b" 101 " not in head.split(b"\r\n")[0]:
            raise BusError("not a WebSocket at %s: %s" % (address, head.split(b"\r\n")[0].decode("latin-1")))
        self.sock.settimeout(None)

    def some(self):
        try:
            got = self.sock.recv(65536)
        except socket.timeout:
            raise BusError("Xipe Totec did not answer")
        except OSError as e:
            raise BusError("the connection to Xipe Totec failed: %s" % e)
        if not got:
            raise BusError("Xipe Totec closed the connection")
        return got

    def exactly(self, n):
        while len(self.buf) < n:
            self.buf += self.some()
        out, self.buf = self.buf[:n], self.buf[n:]
        return out

    def frame(self, op, data):
        n, mask = len(data), os.urandom(4)
        size = bytes([0x80 | n]) if n < 126 else b"\xfe" + struct.pack(">H", n) if n < 65536 else b"\xff" + struct.pack(">Q", n)
        pad = (mask * (n // 4 + 1))[:n]
        body = (int.from_bytes(data, "big") ^ int.from_bytes(pad, "big")).to_bytes(n, "big")
        try:
            self.sock.sendall(bytes([0x80 | op]) + size + mask + body)
        except OSError as e:
            raise BusError("the connection to Xipe Totec failed: %s" % e)

    def send(self, text):
        self.frame(1, text.encode())

    def ready(self, timeout):
        """is there something to read (timeout None: wait for it)"""
        return bool(self.buf) or bool(select.select([self.sock], [], [], timeout)[0])

    def recv(self):
        parts, size = [], 0
        while True:
            a, b = self.exactly(2)
            n = b & 127
            n = struct.unpack(">H", self.exactly(2))[0] if n == 126 else struct.unpack(">Q", self.exactly(8))[0] if n == 127 else n
            size += n
            if size > MAX or b & 128:
                raise BusError("a frame that cannot be read")
            data, op = self.exactly(n), a & 15
            if op == 9:
                self.frame(10, data)
            elif op == 8:
                raise BusError("Xipe Totec closed the connection")
            elif op in (0, 1, 2):
                parts.append(data)
                if a & 128:
                    return b"".join(parts).decode("utf-8", "replace")
            if op > 7:
                size -= n


class Xipe:
    def __init__(self, address=None):
        self.ws = WebSocket(address or url())
        self.n, self.notes = 0, []
        self.project = (self.call("initialize") or {}).get("project") or {}

    def ask(self, method, params=None):
        self.n += 1
        rid = "tzp-%d" % self.n
        self.ws.send(json.dumps({"jsonrpc": "2.0", "id": rid, "method": method, "params": params or {}}, ensure_ascii=False))
        return rid

    def message(self):
        return json.loads(self.ws.recv())

    def answer(self, rid):
        while True:
            m = self.message()
            if m.get("id") == rid:
                return m
            if "method" in m:
                self.notes.append(m)

    def call(self, method, params=None):
        m = self.answer(self.ask(method, params))
        if m.get("error"):
            raise BusError("xipe %s: %s" % (method, said_error(m["error"])))
        return m.get("result")

    def line(self, text):
        """one line as it is -> (what Xipe Totec says of it, whether it went well)"""
        m = self.answer(self.ask("input", {"text": text}))
        said = (m.get("dialogue") or {}).get("text")
        if m.get("error"):
            return said or "! " + said_error(m["error"]), False
        outcomes = (m.get("result") or {}).get("outcomes") or []
        return said or "", all(o.get("ok", True) for o in outcomes)

    def evaluate(self, method, params):
        """a method the server evaluates in the background -> when its pass has ended"""
        started = self.call(method, params)
        pid = (started or {}).get("pass_id")
        while True:
            for m in self.notes:
                p = m.get("params") or {}
                if m["method"] == "notify/passCompleted" and p.get("pass_id") == pid:
                    if not p.get("ok"):
                        raise BusError("xipe %s: %s" % (method, said_error(p.get("error") or {})))
                    return p.get("result")
            self.notes = []
            m = self.message()
            if "method" in m:
                self.notes.append(m)

    def close(self):
        self.ws.sock.close()


def said_error(e):
    return str(e.get("message") or e.get("code") or e) if isinstance(e, dict) else str(e)


# -- the tables: an answer's fields -> rows -------------------------------------------------------
WAITING = {"agent": "proposed", "changed": "body changed"}
# what may be shown as it is. method/list is asked too, but it is not enough alone: it says of record/discard and
# eval/cancel that they write nothing (the Book), and they do throw away and stop
READS = ("card/get card/list card/search cell/resolve eval/status graph/export graph/neighbors method/list node/resolve "
         "project/list record/list roster row/check row/depends row/list").split()


def class_rows(cards):
    """the functions whose class waits for a person: an agent's proposal, or a body changed since it was approved"""
    return [{**c, "why": WAITING[c["effect_source"]], "reason": c.get("effect_reason") or "" if c["effect_source"] == "agent" else ""}
            for c in cards if c.get("effect_source") in WAITING]


def seen(card):
    """what a person approves by: if any of it is not what they saw, they have not seen it"""
    return tuple(card.get(k) for k in ("id", "label", "effect", "effect_source", "effect_reason", "path", "line"))


def approve(x, rows):
    """the classes of these rows, all or none, and only as they were shown"""
    now = {c["id"]: c for c in x.call("card/list")["cards"]}
    other = [r["label"] for r in rows if r["id"] not in now or seen(now[r["id"]]) != seen(r)]
    if other:
        raise BusError("not approved: changed since it was shown (Ctrl+R): %s" % ", ".join(other))
    return x.call("effect/approve", {"ids": [r["id"] for r in rows]})["approved"]


def sentence(row, labels):
    def refs(text):
        out = str(text)
        for i, label in labels.items():
            if i in out:
                out = out.replace("⟦%s⟧" % i, "⟦%s#%s⟧" % (label, i[-4:]))
        return out
    head = "%s (%s)" % (row.get("label") or "?", ", ".join(refs(a) for a in row.get("args") or []))
    if row.get("state") == "eval_error":
        return head + " → (error)"
    return head + " → " + ("(not evaluated)" if row.get("value") is None else str(row["value"]))


def calc_rows(rows):
    labels = {r["id"]: r["label"] for r in rows if r.get("label")}
    return [{**r, "sentence": sentence(r, labels), "function": {True: "ok", False: "gone"}.get(r.get("linked"), "")} for r in rows]


def raw(x, method, params):
    """a method's answer as rows: the list it is, or the one list it holds, else its keys"""
    m = next((m for m in x.call("method/list")["methods"] if m["name"] == method), None)
    if not m:
        raise BusError("%s is not a method Xipe Totec lists" % method)
    if method not in READS or m["writes"] or m.get("confirm") or m.get("repl") or m["route"] != "dispatch":
        raise BusError("%s is not shown as a table: it is not one that only reads (xipe <line> sends it)" % method)

    def value(v):
        try:
            return json.loads(v) if v[:1] in "[{" and v else v
        except ValueError:
            return v
    got = x.call(method, {k: value(v) for k, v in params.items()})
    if isinstance(got, dict):
        lists = [v for v in got.values() if isinstance(v, list)]
        got = lists[0] if len(lists) == 1 else [{"key": k, "value": v} for k, v in got.items()]
    return [r if isinstance(r, dict) else {"value": r} for r in (got if isinstance(got, list) else [got])]


# -- the dialogue, in a terminal ------------------------------------------------------------------
def talk():
    """lines as they are, on one connection, so a dialogue Xipe Totec holds goes on with the next line"""
    import readline  # noqa: F401  (the line's editing and its past)
    import threading
    out, turn = threading.Lock(), {}

    def say(text):
        with out:
            print(text.rstrip("\n"), flush=True)

    def hear(x):
        try:
            while True:
                m = x.message()
                if m.get("id") in turn:
                    turn.pop(m.pop("id")).append(m)
                    x.heard.set()
                elif m.get("method") == "notify/nodeChanged":
                    p = m.get("params") or {}
                    say("# a function changed: %s" % (p.get("id") or ""))
        except (BusError, ValueError, OSError) as e:
            x.gone = str(e)
            x.heard.set()

    def connect():
        x = Xipe()
        x.heard, x.gone = threading.Event(), None
        threading.Thread(target=hear, args=(x,), daemon=True).start()
        say("# %s  %s" % (x.project.get("id"), x.project.get("root")))
        return x

    x = None
    try:
        x = connect()
    except BusError as e:
        say("! %s" % e)
    while True:
        try:
            line = input("xipe> ")
        except EOFError:
            return
        except KeyboardInterrupt:
            print()
            continue
        if not line.strip():
            continue
        try:
            if x is None or x.gone:
                x = connect()
            got = []
            x.heard.clear()
            x.n += 1
            rid = "tzp-%d" % x.n
            turn[rid] = got             # before it is sent: the answer may be faster than this thread
            x.ws.send(json.dumps({"jsonrpc": "2.0", "id": rid, "method": "input", "params": {"text": line}}, ensure_ascii=False))
            while not got and not x.gone:
                x.heard.wait()
                x.heard.clear()
            if not got:
                say("! " + x.gone)
                continue
            text = (got[0].get("dialogue") or {}).get("text")
            say(text or ("! " + said_error(got[0]["error"]) if got[0].get("error") else "ok"))
        except KeyboardInterrupt:
            say("# not waited for; it goes on in Xipe Totec (eval/cancel stops an evaluation)")
        except BusError as e:
            say("! %s" % e)
