import json, os, socket, sys, threading, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from tzp import bus, grid, xipe


class FakeXipe:
    """a WebSocket server of one connection: every request is answered by answers[method], a list is said frame by frame"""

    def __init__(self, answers):
        self.s = socket.socket(); self.s.bind(("127.0.0.1", 0)); self.s.listen(1)
        self.url, self.answers, self.asked = "ws://127.0.0.1:%d/" % self.s.getsockname()[1], answers, []
        threading.Thread(target=self.run, daemon=True).start()

    def run(self):
        c, _ = self.s.accept(); f = c.makefile("rb"); self.head = b""
        while not self.head.endswith(b"\r\n\r\n"): self.head += f.readline()
        c.sendall(b"HTTP/1.1 101 Switching Protocols\r\n\r\n")
        def frame(first, data):
            n = len(data)
            c.sendall(bytes([first]) + (bytes([n]) if n < 126 else b"\x7e" + n.to_bytes(2, "big") if n < 65536 else b"\x7f" + n.to_bytes(8, "big")) + data)
        while True:
            h = f.read(2)
            if len(h) < 2: return
            n = h[1] & 127
            n = int.from_bytes(f.read(2), "big") if n == 126 else int.from_bytes(f.read(8), "big") if n == 127 else n
            mask, data = f.read(4), f.read(n)
            data = bytes(b ^ mask[i % 4] for i, b in enumerate(data))
            if h[0] & 15 != 1: self.asked.append((h[0] & 15, data)); continue
            m = json.loads(data); self.asked.append((m["method"], m["params"]))
            a = self.answers.get(m["method"], {})
            for extra in a.get("before", []): frame(0x81, json.dumps(extra).encode())
            body = json.dumps({"id": m["id"], **({"error": a["error"]} if "error" in a else {"result": a.get("result"), "dialogue": a.get("dialogue")})}).encode()
            frame(0x89, b"hi"); frame(0x01, body[:7]); frame(0x80, body[7:])      # a ping, then the answer in two pieces


class XipeTest(unittest.TestCase):
    CARD = {"id": "n1", "label": "C.f/1", "effect": "pure", "effect_source": "agent", "effect_reason": "r", "path": "c.ex", "line": 2}

    def test_the_wire(self):
        big = "é" * 70000
        note = {"method": "notify/passCompleted", "params": {"pass_id": "p", "ok": True, "result": {"results": [1]}}}
        s = FakeXipe({"initialize": {"result": {"project": {"root": "/r"}}}, "x": {"result": big}, "no": {"error": {"code": "c", "message": "why"}},
                      "eval/run": {"before": [note], "result": {"pass_id": "p"}}, "input": {"dialogue": {"text": "said"}, "result": {"outcomes": [{"ok": False}]}}})
        x = xipe.Xipe(s.url)
        self.assertNotIn(b"origin", s.head.lower())
        self.assertEqual((x.project["root"], x.call("x", {"v": big})), ("/r", big))
        self.assertIn(("x", {"v": big}), s.asked); self.assertIn((10, b"hi"), s.asked)
        with self.assertRaisesRegex(bus.BusError, "why"): x.call("no")
        self.assertEqual(x.evaluate("eval/run", {}), {"results": [1]})     # its end came before its start was answered
        self.assertEqual(x.line("do 'a b'"), ("said", False)); self.assertIn(("input", {"text": "do 'a b'"}), s.asked)
        x.close()
        with self.assertRaisesRegex(bus.BusError, "this machine"): xipe.Xipe("ws://example.com/")

    def test_approval_only_of_what_was_seen(self):
        shown = xipe.class_rows([self.CARD, {**self.CARD, "effect_source": "user"}, {**self.CARD, "effect_source": None}])
        self.assertEqual([(r["why"], r["reason"]) for r in shown], [("proposed", "r")])
        class X:
            def __init__(self, card): self.card, self.did = card, []
            def call(self, m, p=None):
                if m == "card/list": return {"cards": [self.card]}
                self.did.append((m, p)); return {"approved": []}
        x = X(dict(self.CARD)); xipe.approve(x, shown); self.assertEqual(x.did, [("effect/approve", {"ids": ["n1"]})])
        for k, v in (("effect", "writes"), ("effect_reason", "other"), ("effect_source", "changed"), ("id", "n2")):
            x = X({**self.CARD, k: v})
            with self.assertRaisesRegex(bus.BusError, "changed since"): xipe.approve(x, shown)
            self.assertEqual(x.did, [])

    def test_rows_and_raw(self):
        r = {"args": ["1"], "state": "ok", "linked": True}
        got = xipe.calc_rows([{**r, "id": "abcdef", "label": "C.f/1", "value": "3"}, {**r, "id": "b", "label": "C.g/1", "args": ["⟦abcdef⟧"], "value": None, "linked": False},
                              {**r, "id": "c", "label": None, "state": "eval_error"}])
        self.assertEqual([g["sentence"] for g in got], ["C.f/1 (1) → 3", "C.g/1 (⟦C.f/1#cdef⟧) → (not evaluated)", "? (1) → (error)"])
        self.assertEqual(got[1]["function"], "gone")
        class X:
            def call(self, m, p=None):
                safe = dict(writes=False, confirm=False, repl=False, route="dispatch")
                return {"methods": [{"name": n, **safe} for n in ("record/discard", "record/list", "roster")]} if m == "method/list" else {"a": 1, "l": [{"x": p}]} if m == "record/list" else {"a": 1}
        self.assertEqual(xipe.raw(X(), "record/list", {"k": "[1]"}), [{"x": {"k": [1]}}])
        self.assertEqual(xipe.raw(X(), "roster", {}), [{"key": "a", "value": 1}])
        for m in ("record/discard", "nope"):
            with self.assertRaises(bus.BusError): xipe.raw(X(), m, {})


class GridTest(unittest.TestCase):
    def test_make_size_del(self):
        import tempfile
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "a", "g.svg")
            self.assertEqual(grid.make("8", "16.5", p, "both")["w"], 8)
            self.assertEqual(grid.size(p), {"w": 8, "h": 16.5, "path": p})
            grid.make(9, 18, p)                                    # a grid is made again
            self.assertEqual(grid.size(p)["w"], 9)
            other = os.path.join(d, "x.svg")
            open(other, "w").write("<svg/>")
            for bad in (lambda: grid.make(8, 16, other), lambda: grid.delete(other), lambda: grid.make(0, 16, p),
                        lambda: grid.make(8, 16, p, "stripes"), lambda: grid.make(8, 16, d), lambda: grid.make(8, 16, p, colour="red;")):
                with self.assertRaises(bus.BusError): bad()
            self.assertTrue(os.path.exists(other))
            grid.delete(p)
            self.assertFalse(os.path.exists(p))
            with self.assertRaises(bus.BusError): grid.main(["make", "8", p], None)


if __name__ == "__main__":
    unittest.main()
