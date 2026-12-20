"""tezcatl's intents, run by an Emacs that shows no window (a daemon of its own, asked with emacsclient).

The declarations are tezcatl's files as they are (command/dialects/emacs/extensions/*.json); only the way there is new:
the form is evaluated by `emacsclient --eval` in the directory of the asker, and the answer is JSON on stdout. An
intent of kind "keys", or one that runs in the browser, has no meaning here and is refused.
"""
import base64
import glob
import json
import os
import re
import shutil
import subprocess

from .bus import BusError

SERVER = "tezcatlipoca"
NEED_CONFIRM = "discards what cannot be had back: --confirm runs it"


def tezcatl_home():
    for p in (os.environ.get("TEZCATL_HOME"), os.path.expanduser("~/my_app/tezcatl")):
        if p and os.path.isdir(os.path.join(p, "command")):
            return p
    raise BusError("tezcatl's declarations are not found (TEZCATL_HOME)")


def load(home=None):
    out = {}
    for f in sorted(glob.glob(os.path.join(home or tezcatl_home(), "command/dialects/emacs/extensions/*.json"))):
        with open(f, encoding="utf-8") as h:
            for it in json.load(h).get("intents", []):
                out[it["id"]] = it
    return out


def elisp_string(v):
    def esc(m):
        c = m.group(0)
        return {"\\": "\\\\", '"': '\\"', "\n": "\\n", "\t": "\\t", "\r": "\\r"}.get(c) or "\\%03o" % ord(c)
    return '"' + re.sub(r'[\\"\x00-\x1f\x7f]', esc, str(v)) + '"'


def literal(value, spec):
    t = spec.get("type", "string")
    if t in ("string", "path"):
        return elisp_string(value)
    if t == "int":
        if not re.fullmatch(r"-?\d+", str(value)):
            raise BusError('%s: an integer, got "%s"' % (spec["name"], value))
        return str(value)
    if t == "bool":
        return "t" if value in (True, "true", "t") else ":false"
    if t == "enum":
        if str(value) not in spec.get("values", []):
            raise BusError("%s: one of %s" % (spec["name"], spec.get("values")))
        return str(value)
    raise BusError('unknown param type "%s"' % t)


def fill(intent, args):
    params = {p["name"]: p for p in intent.get("params", [])}
    extra = [k for k in args if k not in params]
    if extra:
        raise BusError("%s has no param %s (it has: %s)" % (intent["id"], ", ".join(extra), ", ".join(params) or "none"))

    def one(m):
        spec = params.get(m.group(1))
        if spec is None:
            raise BusError("%s needs {{%s}}, which only the browser knows" % (intent["id"], m.group(1)))
        v = args.get(spec["name"])
        if v in (None, ""):
            v = spec.get("default")
        if v in (None, ""):
            if spec.get("required"):
                raise BusError('missing param "%s"' % spec["name"])
            v = ""
        return literal(v, spec)
    return re.sub(r"\{\{\s*([A-Za-z0-9_.-]+)\s*\}\}", one, intent["emacs"]["form"])


# The answer crosses as base64 of JSON: emacsclient prints a Lisp string, and base64 needs no unescaping
ANSWER = """(let ((default-directory %s))
  (base64-encode-string (json-serialize
    (condition-case e (list :ok t :value (let ((v %s)) (if (null v) :null v)))
      (quit (list :ok :false :value "interrupted"))
      (error (list :ok :false :value (error-message-string e))))) t))"""
# an intent whose form returns a process (later): waited for here; Emacs goes on answering others meanwhile
LATER = """(let ((p %s)) (unless (processp p) (error "a later intent's form did not return a process"))
  (while (process-live-p p) (accept-process-output p 0.1)) (accept-process-output nil 0.05)
  (let* ((f (process-get p 'tez-output)) (o (or (and f (ignore-errors (funcall f p))) "")) (c (process-exit-status p)))
    (if (eq c 0) (list :exit 0 :output o) (error "exited %%s: %%s" c o))))"""


def form(intent, args, cwd):
    em = intent.get("emacs") or {}
    if em.get("kind") != "eval" or not em.get("form"):
        raise BusError("%s is not an evaluation in Emacs: it has no meaning outside tezcatl's pages" % intent["id"])
    f = fill(intent, args)
    if em.get("later"):
        f = LATER % f
    return ANSWER % (elisp_string(os.path.join(cwd, "")), f)


def emacs_bin(name):
    d = os.environ.get("TZP_EMACS_BIN")
    p = os.path.join(d, name) if d else shutil.which(name)
    if not p or not os.path.exists(p):
        raise BusError("%s is not found (PATH, or TZP_EMACS_BIN=<its directory>)" % name)
    return p


def server():
    return os.environ.get("TZP_EMACS_SERVER", SERVER)


def run(intent, args, cwd=None, confirmed=False, timeout=None):
    if intent.get("discards") and not confirmed:
        raise BusError("%s %s" % (intent["id"], NEED_CONFIRM))
    f = form(intent, args, cwd or os.getcwd())
    r = subprocess.run([emacs_bin("emacsclient"), "-s", server(), "--eval", f],
                       capture_output=True, text=True, timeout=timeout,
                       stdin=subprocess.DEVNULL, start_new_session=True)   # it must not touch the terminal VisiData is on
    if r.returncode != 0:
        why = r.stderr.strip()
        if "can't find socket" in why or "can't connect" in why:
            why = "Emacs is not running for tezcatlipoca: tzp emacs start"
        raise BusError(why or "emacsclient exited %d" % r.returncode)
    try:
        answer = json.loads(base64.b64decode(r.stdout.strip().strip('"'), validate=True))
    except ValueError:
        raise BusError("not an answer: %s" % r.stdout.strip()[:200])
    if answer["ok"] is not True:
        raise BusError(str(answer["value"]))
    return answer["value"]
