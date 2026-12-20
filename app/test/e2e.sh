#!/usr/bin/env bash
# The whole window on a virtual display of its own, with an Emacs, a socket and a git repository of its own; nothing of
# yours is touched. nix run .#e2e (the package), or in nix develop: app/test/e2e.sh (the files here)
A=$(cd "$(dirname "$0")/.." && pwd); S=$(mktemp -d); mkdir -p "$S"/{cache,cfg,rec,state}; mkdir -m 700 "$S/run"
export PATH=${TZP_BIN:-$A/bin}:$PATH TZP_SOCKET=$S/run/bus.sock TZP_EMACS_SERVER=tzptest$$ XDG_CACHE_HOME=$S/cache XDG_CONFIG_HOME=$S/cfg XDG_STATE_HOME=$S/state \
  GSK_RENDERER=cairo GDK_BACKEND=x11 SHELL=/bin/sh; unset WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS XMODIFIERS
export GTK_IM_MODULE=gtk-im-context-simple   # your input method is not typed into
[ -n "$TZP_BIN" ] && unset GTK_PATH GI_TYPELIB_PATH PYTHONPATH GDK_PIXBUF_MODULE_FILE TZP_ENV_BEFORE
bad=0
check() { local n=0; until eval "$2" >/dev/null 2>&1; do n=$((n+1)); if [ $n -gt 100 ]; then echo "FAIL $1"; bad=1; return 1; fi; sleep 0.05; done; echo "ok   $1"; }
end() { tzp emacs stop; kill $W $T $X 2>/dev/null; wait; [ -n "$KEEP" ] && echo "kept: $S" || rm -rf "$S"; }
trap end EXIT
Xvfb -displayfd 3 -screen 0 1400x900x24 3>"$S/display" 2>/dev/null & X=$!
git init -q "$S/repo"; cd "$S/repo" || exit 1; git config user.name t; git config user.email t@example.invalid
echo one >"a b.txt"; echo one >c.txt; git add .; git commit -qm first; echo two >>"a b.txt"; echo two >>c.txt; echo n >new.txt
tzp emacs start >"$S/emacs.log" 2>&1 & E=$!
check "a display" '[ -s $S/display ]' || exit 1
DISPLAY=:$(cat "$S/display"); export DISPLAY
tzp window --cwd "$S/repo" >"$S/window.log" 2>&1 & W=$!
check "the window and its bus" 'tzp panels' || { cat "$S/window.log"; exit 1; }
wait $E; check "Emacs without a window" 'tzp emacs status | grep -q running,' || cat "$S/emacs.log"
check "only one window" '! tzp window --cwd / && tzp window 2>&1 | grep -q "already running"'
check "a query intent" '[ $(tzp intent magit.changed-files | grep -c section) = 3 ]'
check "a discard is refused" '! tzp intent magit.discard-file section=unstaged path="$S/repo/c.txt" && grep -q two c.txt'
tzp send shell 'echo hello-$((6*7))'; check "typed into a terminal" 'tzp read shell | grep -q ^hello-42'
if [ -n "$TZP_BIN" ]; then
  tzp send shell "env >'$S/env'; echo >'$S/env.done'"
  check "a terminal has your environment, not the package's" '[ -e $S/env.done ] && grep -q ^TZP_PANEL=shell $S/env && ! grep -qE "^(GTK_PATH|GI_TYPELIB_PATH|PYTHONPATH|GDK_PIXBUF_MODULE_FILE|TZP_ENV_BEFORE)=" $S/env'
fi
tzp open c.txt:2 >/dev/null; check "opened in Kakoune at the line" 'tzp read edit | grep -q "c.txt 2:1"'
check "a missing file is said" 'tzp open nofile.txt 2>&1 | grep -q "no file"'
tzp spawn panel=table cmd="tzp table magit.changed-files"
check "an answer in VisiData" 'tzp read table | grep -q "unstaged.*c.txt"'
tzp send table "$(printf 'j\033s')" enter=false; check "Alt+s on a row stages its file" '[ "$(git diff --cached --name-only)" = "a b.txt" ]'
tzp send table "$(printf 'G')" enter=false; check "the table was asked again" 'tzp read table | grep -q "staged.*a b.txt"'
tzp open c.txt:1 >/dev/null; tzp send table ""$'\r' enter=false; check "Enter opens the row's file" 'tzp read edit | grep -q "a b.txt"'
tzp spawn panel=table cmd="tzp table magit.branches"; check "another table in its place" 'tzp read table | grep -q upstream'
git reset -q; tzp book magit.changed-files "$S/b.json" >/dev/null; tzp run "$S/b.json" >/dev/null
check "a book made from an intent, run over the bus" '[ $(git diff --cached --name-only | wc -l) = 3 ]'
cat >"$S/b2.json" <<'J'
{"columns":["id","input","line","wait","auto","status","note","w"],"defaults":{"input":"shell","auto":"T","wait":"0.5"},"keys":{"bad":["FAIL"]},
 "rows":[["1","","echo row-{w};e","","","","","x"],["2","","echo FAIL now;e"],["3","","echo never;e","","F"],["4","t","intent no.such"],["5","nopanel","x"]]}
J
tzp run "$S/b2.json" >/dev/null
check "a book to a terminal: done bad skip err send-failed" '[ "$(python3 -c "import json;print(*[r[5] for r in json.load(open(\"$S/b2.json\"))[\"rows\"]])")" = "done bad skip err send-failed" ]'
echo '{}' >"$S/rec/2026-01-01.jsonl"; tzp tail citlalpol "$S/rec" & T=$!
check "following the records" 'ls -l /proc/$T/fd /proc/$(pgrep -P $T || echo $T)/fd | grep -q jsonl'
for r in '"pass","proto":"tcp","port":443,"to_auth":"zoozve"' '"pass","proto":"http","port":80,"method":"GET","path":"/a.png"' \
  '"pass","proto":"http","port":80,"method":"GET","path":"/b.png"' '"refuse","proto":"tcp","port":22' '"pass","proto":"dns","port":53'; do echo "{\"decision\":$r}"; done >>"$S/rec/2026-01-01.jsonl"
check "records fly, the same together" 'tzp panels | grep -q "\"flying\": 4"'; tzp shot "${SHOT:-$S/shot.png}" >/dev/null
check "and land" 'tzp panels | grep -q "\"flying\": 0"'
cat >"$S/v1.svg" <<'J'
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 100 50"><path id="way" d="M 10,10 L 90,10" stroke="red"/><rect id="box" x="10" y="20" width="20" height="10" fill="gray"/><circle id="dot" r="4"/><text id="say" x="50" y="40" font-size="8">a</text></svg>
J
cat >"$S/v1.json" <<'J'
{"version":1,"image":"v1.svg","rules":[{"when":"running:x/*","effects":[{"target":"box","type":"pulse","color":"#f00"},{"target":"box","type":"rotate","deg":30},{"target":"dot","type":"travel","path":"way"},{"target":"say","type":"text","value":"run"},{"target":"way","type":"glow"}]},
{"when":"completed:x/*","effects":[{"target":"box","type":"reset"},{"target":"dot","type":"reset"},{"target":"say","type":"reset"},{"target":"way","type":"reset"}]}]}
J
tzp show "$S/v1.json"; tzp activity address=running:x/eval >/dev/null
check "tezcatl's activity.json, its effects" '[ $(tzp panels | grep -cE "^   \"(box|dot|say|way)\"") = 4 ] && tzp shot $S/v1.png'
tzp activity address=completed:x/eval >/dev/null; check "and reset" 'tzp panels | grep -q "\"changed\": \[\]"'
rect() { tzp panels | python3 -c "import json,sys;print(*json.load(sys.stdin)['$1']['rect'])"; }
wide() { set -- $(rect "$1"); echo "$3"; }
export -f rect wide
pid() { tzp panels | python3 -c "import json,sys;print(json.load(sys.stdin)['$1']['pid'])"; }
was=$(pid shell)
tzp skin main 1,3 >/dev/null; check "skin main" '[ $(wide edit) -lt 360 ] && [ $(wide table) -gt 1040 ]'
tzp focus shell; tzp skin zoom >/dev/null; check "skin zoom" '[ $(wide shell) -gt 1200 ]'
tzp skin save mine >/dev/null; tzp skin unzoom >/dev/null; check "skin unzoom" '[ $(wide edit) -lt 360 ]'
tzp skin axis v >/dev/null; check "skin axis v" '[ "$(rect table | cut -d" " -f2)" = "$(rect picture | cut -d" " -f2)" ]'; tzp skin axis h >/dev/null
tzp skin add 2 shell >/dev/null; check "skin add" 'tzp read shell2 | grep -q "\$"'
tzp skin switch hor 1 2 >/dev/null; check "what runs goes on through it all" '[ "$(pid shell)" = '"$was"' ] && tzp read shell | grep -q FAIL'
tzp send shell2 "sleep 600"; check "a busy panel is not closed" 'tzp skin del shell2 2>&1 | grep -q "something runs"'
tzp skin! del shell2 >/dev/null; check "skin! del closes it" '! tzp panels | grep -q shell2'
check "an editor is not closed either" 'tzp skin del edit 2>&1 | grep -q "kak runs"'
tzp skin read mine >/dev/null; check "skin read: the sizes saved, without the zoom" 'tzp skin | grep -q "^h 1,3 | edit:3 shell:2 | picture:2 table:3" && [ "$(pid shell)" = '"$was"' ]'
win=$(xdotool search --name "^tezcatlipoca$" | tail -1); xdotool windowfocus --sync "$win"
F12=96   # its keycode: by name, xdotool presses Alt with it on this keyboard
xdotool key $F12 colon; xdotool type "skin main 1,1"; xdotool key Return; check "typed in the line" 'tzp skin | grep -q "^h 1,1"'
xdotool type "skin equal"; xdotool key Return; check "the line keeps the keys for the next" 'tzp skin | grep -q "edit:1 shell:1\|picture:1 table:1"'
xdotool key Up Up Return; xdotool key Escape $F12 z; check "its past, and the lead key's z" 'tzp skin | grep -q ":10"'
xdotool key $F12 z; check "z again" '! tzp skin | grep -q ":10"'
set -- $(rect edit); xdotool mousemove $(( $1 + $3 + 2 )) 300 mousedown 1 mousemove_relative -- -200 0 mousemove_relative -- -100 0 mouseup 1
check "a border dragged" '[ $(wide edit) -lt 450 ]'
[ -n "$SHOT" ] && tzp shot "$SHOT-skin.png" >/dev/null
check "no error in the window" '! grep -E "Traceback|Error|CRITICAL" $S/window.log' || grep -v Fontconfig "$S/window.log" | tail -20
exit $bad
