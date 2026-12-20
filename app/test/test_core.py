import json, os, socket, sys, tempfile, threading, unittest
sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))
from tzp import activity, book, bus, intents, lines, skin, xipe

HERE = os.path.dirname(os.path.abspath(__file__))


class Client:
    def __init__(self): self.got = []
    def send(self, m): self.got.append(m)


class BusTest(unittest.TestCase):
    def test_answers_errors_and_topics(self):
        b, c = bus.Bus(), Client()
        b.verb("add", lambda a, _: a["x"] + 1, "")
        later = bus.Later()
        b.verb("slow", lambda a, _: later, "")
        b.dispatch('{"id":1,"verb":"add","args":{"x":2}}', c)
        b.dispatch('{"id":2,"verb":"nope"}', c)
        b.dispatch("not json", c)
        b.dispatch('{"id":3,"verb":"slow"}', c)
        self.assertEqual(c.got[0], {"id": 1, "ok": True, "result": 3})
        self.assertFalse(c.got[1]["ok"]); self.assertFalse(c.got[2]["ok"]); self.assertEqual(len(c.got), 3)
        later.settle(True, "x"); later.settle(True, "again")
        self.assertEqual(c.got[3:], [{"id": 3, "ok": True, "result": "x"}])
        b.dispatch('{"id":4,"verb":"subscribe","args":{"topics":["a"]}}', c)
        self.assertEqual((b.publish("a", 1), b.publish("b", 1)), (1, 0))

    def test_socket_is_private_and_single(self):
        with tempfile.TemporaryDirectory() as d:
            p = os.path.join(d, "r", "bus.sock")
            s = bus.listen(p)
            self.assertEqual(os.stat(p).st_mode & 0o777, 0o600)
            with self.assertRaises(bus.BusError): bus.listen(p)
            s.close()
            bus.listen(p).close()        # a dead one is replaced


class LinesTest(unittest.TestCase):
    def test_lines(self):
        self.assertEqual(lines.parse('intent magit.stage-file path="/a b/c=d"'),
                         ("intent", {"id": "magit.stage-file", "params": {"path": "/a b/c=d"}}))
        self.assertEqual(lines.parse("open lib/x.ex:12"), ("open", {"place": "lib/x.ex:12"}))
        self.assertTrue(lines.parse("intent! x.y")[1]["confirm"])
        self.assertEqual(lines.typed("echo a;;b;e"), "echo a;b\r")


class SkinTest(unittest.TestCase):
    CAT = {"shell": {}, "edit": {"cmd": ["kak"], "once": True}}

    def skin(self): return skin.Skin(json.load(open(os.path.join(HERE, "../layouts/default.json"), encoding="utf-8")))

    def run_(self, s, line, here="edit"): return s.command(line.split(), here, self.CAT)

    def test_sizes(self):
        s = self.skin()
        self.run_(s, "main 1,4"); self.run_(s, "sub 5,1 2")
        self.assertEqual(s.said(), "h 1,4 | edit:3 shell:2 | picture:5 table:1")
        self.run_(s, "zoom"); self.assertEqual(s.said(), "h 10,1 | edit:10 shell:1 | picture:5 table:1")
        self.run_(s, "zoom 5", "table"); self.assertEqual(s.said(), "h 1,5 | edit:3 shell:2 | picture:1 table:5")
        self.run_(s, "unzoom"); self.assertEqual(s.said(), "h 1,4 | edit:3 shell:2 | picture:5 table:1")
        self.run_(s, "equal -s"); self.assertEqual(s.said(), "h 1,4 | edit:1 shell:1 | picture:5 table:1")
        for bad in ("main 1", "main 0,1", "main a,b", "sub 1,2 9", "zoom 1", "unzoom", "nope", "add", "switch ver 1 9", "__init__"):
            with self.assertRaises(bus.BusError, msg=bad): self.run_(s, bad)

    def test_places(self):
        s = self.skin()
        self.assertEqual(self.run_(s, "add 2 1 shell"), "shell2")
        self.assertEqual(self.run_(s, "add shell"), "shell3")
        self.assertEqual(s.ids(), ["edit", "shell", "shell3", "shell2", "picture", "table"])
        with self.assertRaisesRegex(bus.BusError, "only one"): self.run_(s, "add edit")
        self.assertEqual(self.run_(s, "del edit"), "shell"); self.assertIsNone(self.run_(s, "del 2 1", "shell"))
        self.run_(s, "switch hor 1 2"); self.assertEqual(s.said(), "h 2,3 | picture:2 table:3 | shell:2 shell3:2")
        self.run_(s, "add line 1"); self.assertEqual(self.run_(s, "focus x -", "picture"), "picture")
        self.run_(s, "del line 1")
        with self.assertRaisesRegex(bus.BusError, "has panels"): self.run_(s, "del line")
        self.assertEqual([self.run_(s, "focus " + w, "picture") for w in ("x", "y", "y -", "2 2", "table")], ["shell", "table", "picture", "shell3", "table"])
        self.run_(s, "axis v"); self.assertEqual(self.run_(s, "focus y", "picture"), "shell")

    def test_rects_fill_the_window_and_drag(self):
        s = self.skin()
        for axis in "hv":
            s.axis = axis
            r = s.rects(1003, 701)
            self.assertEqual((max(x + w for x, y, w, h in r.values()), max(y + h for x, y, w, h in r.values())), (1003, 701))
            self.assertEqual(sum(w * h for x, y, w, h in r.values()) < 1003 * 701, True)
        s.axis = "h"
        x, y, w, h = s.rects(1004, 704)["edit"]
        self.assertEqual((s.border(w + 2, 300, 1004, 704), s.border(50, h + 2, 1004, 704), s.border(50, 50, 1004, 704)), ((None, 0), (0, 0), None))
        s.drag((None, 0), [3, 2], -100, 1004); self.assertEqual(s.ratio, [50, 50])
        s.drag((None, 0), [3, 2], -9999, 1004); self.assertEqual(s.ratio, [2, 98])

    def test_saved(self):
        s = self.skin(); self.assertEqual(skin.Skin(s.doc()).doc(), s.doc())
        for bad in ({}, {"columns": [[{"id": "a"}, {"id": "a"}]]}, {"columns": [[]], "ratio": [1, 2]}, {"columns": [[{"id": "a", "ratio": 0}]]}):
            with self.assertRaises(bus.BusError): skin.Skin(bad)

    def test_line(self):
        self.assertEqual(lines.parse("skin! del shell"), ("skin", {"words": ["del", "shell"], "force": True}))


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

    def test_its_line_is_unread(self):
        self.assertEqual(lines.parse("""xipe do row/add 'args=["a b"]'"""), ("xipe", {"text": """do row/add 'args=["a b"]'"""}))


def no_tezcatl():
    try: intents.tezcatl_home()
    except bus.BusError: return True


class BookTest(unittest.TestCase):
    def doc(self, rows):
        return {"columns": book.FIXED + ["p"], "defaults": {"auto": "T"}, "rows": [
            dict(zip(book.FIXED + ["p"], r)) for r in rows]}

    def test_order_skip_expand(self):
        d = self.doc([["10", "t", "b {p} {q}", "", "T", "", "", "X"], ["2", "t", "a", "", "F", "", "", ""], ["1", "t", "a", "", "T", "err", "", ""]])
        row, why = book.next_row(d)
        self.assertEqual((row["id"], why), ("2", "1"))
        row["status"] = "skip"
        row, why = book.next_row(d)
        self.assertEqual((row["id"], why, book.expand(d, row)), ("10", None, "b X {q}"))
        self.assertEqual(book.match({"err": ["! "]}, ["ok", "! no"]), ("err", "! no"))

    @unittest.skipIf(no_tezcatl(), "needs tezcatl's files")
    def test_tezcatl_template_round_trip(self):
        d = book.load(os.path.join(intents.tezcatl_home(), "tasks/run/magit_stage.json"))
        it = intents.load()["magit.changed-files"]
        book.add_answer(d, it["result"]["book"], [{"section": "unstaged", "path": "/r/a b"}])
        self.assertEqual(book.expand(d, d["rows"][0]), 'intent magit.stage-file path="/r/a b"')
        with tempfile.TemporaryDirectory() as t:
            p = os.path.join(t, "b.json"); book.save(d, p)
            self.assertEqual(book.load(p)["rows"], d["rows"])


@unittest.skipIf(no_tezcatl(), "needs tezcatl's files")
class IntentTest(unittest.TestCase):
    def test_every_eval_intent_can_be_filled(self):
        n = 0
        for it in intents.load().values():
            if (it.get("emacs") or {}).get("kind") != "eval": continue
            args = {p["name"]: {"int": "1", "enum": (p.get("values") or [""])[0]}.get(p["type"], "x") for p in it.get("params", [])}
            try: f = intents.form(it, args, "/tmp")
            except bus.BusError as e: self.assertIn("only the browser knows", str(e)); continue
            self.assertNotIn("{{", f); n += 1
        self.assertGreater(n, 20)

    def test_quoting_and_refusals(self):
        self.assertEqual(intents.elisp_string('a"\\\n\x01'), '"a\\"\\\\\\n\\001"')
        its = intents.load()
        with self.assertRaisesRegex(bus.BusError, "confirm"): intents.run(its["magit.discard-file"], {})
        with self.assertRaisesRegex(bus.BusError, "missing"): intents.fill(its["magit.stage-file"], {})
        with self.assertRaisesRegex(bus.BusError, "no param"): intents.fill(its["magit.stage-file"], {"pth": "x"})


class ActivityTest(unittest.TestCase):
    def test_citlalpol(self):
        r = activity.Rules(json.load(open(os.path.join(HERE, "../scenes/citlalpol/activity.json"), encoding="utf-8")))
        self.assertEqual(r.problems, [])
        fly = lambda row, a="record:citlalpol/": [(e["text"], e["path"]) for e in r.effects(
            {"address": a + row["decision"], "row": row}) if e["type"] == "fly"]
        self.assertEqual(fly({"decision": "pass", "proto": "connect", "port": 443}), [("🛜", ["leg-in", "leg-out"])])
        self.assertEqual(fly({"decision": "refuse", "proto": "tcp", "port": 22}), [("⌨️", ["leg-in"])])
        svg = open(os.path.join(HERE, "../scenes/citlalpol/scene.svg"), encoding="utf-8").read()
        for i in r.ids(): self.assertIn('id="%s"' % i, svg)

    def test_version_1(self):
        r = activity.Rules({"version": 1, "image": "a.svg", "rules": [
            {"when": "running:x/*", "effects": [{"target": "e", "type": "pulse"}]},
            {"when": "a.b", "effects": [{"target": "e", "type": "nope"}]}]})
        self.assertEqual(len(r.effects({"address": "running:x/a/b"})), 1)
        self.assertEqual(r.effects({"address": "running:xx"}), [])
        self.assertEqual(len(r.problems), 1)


if __name__ == "__main__":
    unittest.main()
