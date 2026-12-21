"""The program as it is run: python3 test/test_killring.py"""
import os
import pty
import select
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

TOOL = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "tools/killring")


class KillringTest(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp(); self.addCleanup(shutil.rmtree, self.d)
        self.env = {**os.environ, "KILLRING_DIR": self.d + "/ring", "TERM": "xterm", "LC_ALL": "C.UTF-8"}; self.env.pop("KILLRING_MAX", None)

    def run_(self, *a, text=b"", rc=0, **env):
        r = subprocess.run([sys.executable, TOOL, *a], input=text, capture_output=True, env={**self.env, **env})
        self.assertEqual(r.returncode, rc, r); self.err = r.stderr.decode()
        return r.stdout

    def picked(self, keys, *a):
        """pick in a terminal of its own, its stdout a pipe -> (stdout, how it ended)"""
        r, w = os.pipe()
        pid, tty = pty.fork()
        if not pid:
            os.dup2(w, 1); os.execve(sys.executable, [sys.executable, TOOL, "pick", *a], self.env)
        os.close(w)
        seen, sent, end = b"", False, time.time() + 15
        while time.time() < end:
            if select.select([tty], [], [], 0.05)[0]:
                try: seen += os.read(tty, 65536)
                except OSError: break
            if not sent and b"remove" in seen: os.write(tty, keys); sent = True
        status = os.waitstatus_to_exitcode(os.waitpid(pid, 0)[1])
        with os.fdopen(r, "rb") as h: got = h.read()
        os.close(tty); self.seen = seen
        return got, status

    def test_the_ring(self):
        self.run_("get", rc=1); self.assertIn("no text 1", self.err); self.run_("add", rc=1)
        odd = b"a\n\tb\xff \xe6\xbc\xa2\n\n"
        self.run_("add", text=odd); self.assertEqual(self.run_("get"), odd)
        self.run_("add", "two"); self.run_("add", "\x1b[31mred"); self.run_("add", "two")
        self.assertEqual([self.run_("get", n) for n in "123"], [b"two", b"\x1b[31mred", odd])
        self.assertNotIn(b"\x1b", self.run_("list")); self.assertEqual(self.run_("list").count(b"\n"), 3)
        self.run_("rm", "2"); self.assertEqual(self.run_("get", "2"), odd)
        for n in ("0", "9", "-1", "x"): self.run_("get", n, rc=1)
        self.run_("add", "three", KILLRING_MAX="2"); self.assertEqual(self.run_("list").count(b"\n"), 2)
        self.assertEqual([os.stat(self.d + p).st_mode & 0o777 for p in ("/ring", "/ring/ring.json")], [0o700, 0o600])
        self.run_("clear"); self.assertEqual(self.run_("list"), b""); self.run_("nope", rc=1)

    def test_at(self):
        for t in ("c", "b", "a"): self.run_("add", t)
        self.run_("add", "--at", "2", "x"); self.assertEqual(self.run_("list"), b"  1  a\n  2  x\n  3  b\n  4  c\n")
        self.run_("add", "--at", "9", "a"); self.assertEqual([self.run_("get", n) for n in "14"], [b"x", b"a"])  # moved, past the end
        self.run_("add", "--at", "2", text=b"from stdin"); self.assertEqual(self.run_("get", "2"), b"from stdin")
        for bad in ("0", "x", "-1"): self.run_("add", "--at", bad, "y", rc=1)
        self.run_("clear"); self.run_("add", "--at", "2", "alone"); self.assertEqual(self.run_("get"), b"alone")

    def test_cut(self):
        self.run_("add", "abcdefghijklmnopqrstuvwxyz")
        self.assertEqual(self.picked(b"q", "--cut", "5"), (b"", 1)); self.assertIn("abcde…".encode(), self.seen)
        self.assertEqual(self.picked(b"fxq"), (b"", 1)); self.assertIn(b"26 letters", self.seen)

    def test_added_at_once(self):
        ps = [subprocess.Popen([sys.executable, TOOL, "add", str(n)], env=self.env) for n in range(8)]
        self.assertEqual([p.wait() for p in ps], [0] * 8); self.assertEqual(self.run_("list").count(b"\n"), 8)

    def test_pick(self):
        for t in ("one", "漢字\x1b[31m", "three\n"): self.run_("add", t)
        self.assertEqual(self.picked(b"jj\r"), (b"one", 0)); self.assertIn("漢字·[31m".encode(), self.seen)
        self.assertEqual(self.picked(b"q"), (b"", 1))
        self.assertEqual(self.picked(b"P"), (b"three\n", 0)); self.assertEqual(self.run_("get").decode(), "漢字\x1b[31m")
        self.assertEqual(self.picked(b"jpkDq", "--to", "cat >>'%s/to'" % self.d), (b"", 0))
        with open(self.d + "/to") as h: self.assertEqual(h.read(), "one")
        self.assertEqual(self.run_("list"), b"  1  one\n")
        self.picked(b"Pq", "--to", "echo no such place >&2; false"); self.assertIn(b"no such place", self.seen)
        self.assertEqual(self.run_("get"), b"one")                       # not removed when it was not taken


if __name__ == "__main__":
    unittest.main()
