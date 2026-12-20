"""The program as it is run: python3 test/test_juncture.py"""
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unittest

APP = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TOOL = os.path.join(APP, "tools/juncture")


class JunctureTest(unittest.TestCase):
    def setUp(self):
        self.d = tempfile.mkdtemp(); self.addCleanup(shutil.rmtree, self.d)
        self.env = {**os.environ, "JUNCTURE_DIR": self.d + "/kept", "TZ": "UTC"}; self.env.pop("JUNCTURE_SLOTS", None)
        self.f = self.d + "/a b.txt"; self.put(b"one\n")

    def put(self, b):
        with open(self.f, "wb") as h: h.write(b)

    def got(self):
        with open(self.f, "rb") as h: return h.read()

    def run_(self, *a, text=b"", rc=0, **env):
        r = subprocess.run([sys.executable, TOOL, *a], input=text, capture_output=True, env={**self.env, **env})
        self.assertEqual(r.returncode, rc, r); self.out, self.err = r.stdout, r.stderr.decode()
        return r.stdout.decode("utf-8", "replace")

    def shape(self):
        return re.sub(r"  \d{4}-\d\d-\d\d \d\d:\d\d:\d\d", "", self.run_("tree", self.f)).splitlines()[1:]

    def test_a_tree_and_no_edit_lost(self):
        self.run_("back", self.f, rc=1); self.assertIn("not set", self.err); self.assertEqual(self.got(), b"one\n")
        self.assertIn("j0", self.run_("set", self.f)); self.assertIn("already set", self.run_("set", self.f))
        self.assertIn("no new point", self.run_("point", self.f))
        os.chmod(self.f, 0o750); self.put(b"two\n"); self.run_("point", self.f, "-m", "a note\n\x1b[31m")
        self.put(b"three\n")                                        # never made a point by the person
        self.assertIn("j2 → j1 (the edits were kept as j2)", self.run_("back", self.f))
        self.assertEqual((self.got(), os.stat(self.f).st_mode & 0o777), (b"two\n", 0o750))
        self.run_("back", self.f); self.assertEqual(self.got(), b"one\n")
        self.run_("back", self.f, rc=1); self.assertIn("at the start", self.err)
        self.run_("forward", self.f); self.run_("forward", self.f); self.assertEqual(self.got(), b"three\n")
        self.run_("forward", self.f, rc=1); self.assertIn("no point ahead of j2", self.err)
        self.run_("go", self.f, "j1"); self.put(b"four\n"); self.run_("point", self.f)
        self.assertEqual(self.shape(), ["└── j0", "    └── j1  a note [31m", "        ├── j2", "        └── j3  ← current"])
        self.run_("go", self.f, "j2"); self.run_("go", self.f, "j0"); self.run_("forward", self.f); self.run_("forward", self.f)
        self.assertEqual(self.got(), b"three\n")                    # forward goes the way last taken
        self.put(b"five\n"); self.run_("go", self.f, "j9", rc=1); self.assertIn("kept as j4", self.err); self.assertEqual(self.got(), b"five\n")

    def test_pipe_leaves_the_file_and_always_answers(self):
        self.run_("back", "--pipe", self.f, text=b"un\n", rc=1); self.assertEqual(self.out, b"un\n")
        self.run_("point", "--pipe", self.f, text=b"un\n"); self.assertEqual(self.out, b"un\n")
        self.run_("back", "--pipe", self.f, text=b"deux\xff\n", rc=0); self.assertEqual(self.out, b"un\n")
        self.run_("forward", "--pipe", self.f, text=b"un\n"); self.assertEqual(self.out, b"deux\xff\n")
        self.run_("point", "--pipe", self.f, text=b"x\n", rc=1, JUNCTURE_DIR="/dev/null/x"); self.assertEqual(self.out, b"x\n")
        self.run_("point", "--pipe", self.f, text=b"y\n", rc=1, JUNCTURE_SLOTS="many"); self.assertEqual(self.out, b"y\n")
        self.assertEqual(self.got(), b"one\n")

    def test_bounds_links_and_the_rest(self):
        link = self.d + "/link"; os.symlink(self.f, link)
        for n in range(6): self.put(b"%d" % n); self.run_("point", link, JUNCTURE_SLOTS="3")
        self.assertEqual(self.shape(), ["└── j0", "    └── j4", "        └── j5  ← current"])
        self.run_("go", link, "j0"); self.assertEqual(self.got(), b"0"); self.assertTrue(os.path.islink(link))
        self.run_("forward", link); self.assertEqual(self.got(), b"4")
        self.assertEqual(self.run_("cat", self.f, "j5"), "5"); self.assertIn("-0\n", self.run_("diff", self.f, "j0")); self.assertIn("+5\n", self.run_("diff", self.f, "j0", "j5"))
        os.unlink(self.f); self.run_("go", self.f, "j5"); self.assertEqual(self.got(), b"5")      # a file deleted comes back
        self.assertIn("3 points, current j5", self.run_("list"))
        modes = {os.stat(os.path.join(p, f)).st_mode & 0o077 for p, _, fs in os.walk(self.d + "/kept") for f in fs if f != ".lock"}
        self.assertEqual((modes, os.stat(self.d + "/kept").st_mode & 0o777), ({0}, 0o700))
        self.run_("forget", self.f); self.assertEqual((self.run_("list"), self.got()), ("", b"5"))

    def test_points_made_at_once(self):
        self.run_("set", self.f)
        ps = [subprocess.Popen([sys.executable, TOOL, "point", "--pipe", self.f], stdin=subprocess.PIPE, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, env=self.env) for _ in range(8)]
        for n, p in enumerate(ps): p.stdin.write(b"%d" % n); p.stdin.close()
        self.assertEqual([p.wait() for p in ps], [0] * 8); self.assertEqual(len(self.shape()), 9)

    @unittest.skipUnless(shutil.which("kak"), "no kak")
    def test_in_kakoune(self):
        os.mkdir(self.d + "/bin"); os.mkdir(self.d + "/run", 0o700); os.symlink(TOOL, self.d + "/bin/juncture")
        env = {**self.env, "PATH": self.d + "/bin:" + os.environ["PATH"], "HOME": self.d, "XDG_RUNTIME_DIR": self.d + "/run", "TMPDIR": self.d}
        def kak(script, **more):
            script = "source '%s/tools/juncture.kak'\n%s\nquit!" % (APP, script.replace("@", self.d))
            subprocess.run(["kak", "-n", "-ui", "dummy", "-e", script, self.f], env={**env, **more}, stdin=subprocess.DEVNULL, capture_output=True, timeout=20)
        def file(n):
            with open(self.d + "/" + n) as h: return h.read()
        texts = ["one\n", "a\nb\nZ\n", "Q\n", "a\nb\nc\nd\n", "a\nb\n\n", "\n", "\\ 'x' \"$y\" %z é\n", "a\nb\nc\n"]
        for old in texts:
            for new in texts:
                if old == new: continue
                self.run_("set", self.f); self.run_("forget", self.f)
                self.put(new.encode()); self.run_("point", self.f); self.put(old.encode()); self.run_("point", self.f)
                kak("juncture back\nwrite -force '@/back'\nexecute-keys u\nwrite -force '@/undone'\njuncture go j0\njuncture forward\nwrite -force '@/there'")
                self.assertEqual((file("back"), file("undone"), file("there"), self.got().decode()), (new, old, old, old))
        kak("execute-keys 'ix<esc>'\njuncture point"); self.assertEqual(self.run_("cat", self.f), "x" + old)     # the unsaved text
        self.run_("forget", self.f)
        for line in ("juncture back", "juncture forget", "juncture go ';touch${IFS}@/bad'"):                        # refused: the text as it was
            os.path.exists(self.d + "/same") and os.unlink(self.d + "/same")
            kak("try %%{ %s }\nwrite -force '@/same'" % line); self.assertEqual(file("same"), old); self.assertFalse(os.path.exists(self.d + "/bad"))
        os.unlink(self.d + "/bin/juncture"); os.unlink(self.d + "/same")
        kak("try %{ juncture back }\nwrite -force '@/same'"); self.assertEqual(file("same"), old)


if __name__ == "__main__":
    unittest.main()
