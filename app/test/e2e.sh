#!/usr/bin/env bash
# The whole window on a virtual display of its own, with an Emacs, a socket and a git repository of its own; nothing of
# yours is touched. nix run .#e2e (the package), or in nix develop: app/test/e2e.sh (the files here)
A=$(cd "$(dirname "$0")/.." && pwd); S=$(mktemp -d); mkdir -p "$S"/{bin,cache,cfg,rec,state}; mkdir -m 700 "$S/run"
export PATH=${TZP_BIN:-$A/bin}:$S/bin:$PATH TZP_SOCKET=$S/run/bus.sock TZP_EMACS_SERVER=tzptest$$ XDG_CACHE_HOME=$S/cache XDG_CONFIG_HOME=$S/cfg XDG_STATE_HOME=$S/state \
  GSK_RENDERER=cairo GDK_BACKEND=x11 SHELL=/bin/sh; unset WAYLAND_DISPLAY DBUS_SESSION_BUS_ADDRESS XMODIFIERS
export GTK_IM_MODULE=gtk-im-context-simple   # your input method is not typed into
[ -n "$TZP_BIN" ] && unset GTK_PATH GI_TYPELIB_PATH PYTHONPATH GDK_PIXBUF_MODULE_FILE TZP_ENV_BEFORE
# Xipe Totec: a store and a port of this test's own, set before anything starts (a panel gets the window's environment), so
# that nothing here can reach the one you work with
export XIPE_TOTEC_STATE_DIR=$S/xipe XIPE_TOTEC_LSP=off MIX_HOME=$S/mix; unset XIPE_TOTEC_LSP_RELAY XIPE_TOTEC_LSP_FS_ROOT
XIPE_TOTEC_PORT=$(python3 -c "import socket;s=socket.socket();s.bind(('127.0.0.1',0));print(s.getsockname()[1])") || exit 1
export XIPE_TOTEC_PORT TZP_XIPE_URL=ws://127.0.0.1:$XIPE_TOTEC_PORT/
unset KILLRING_DIR KILLRING_MAX JUNCTURE_DIR      # in XDG_STATE_HOME, above
bad=0
check() { local n=0; until eval "$2" >/dev/null 2>&1; do n=$((n+1)); if [ $n -gt 100 ]; then echo "FAIL $1"; bad=1; [ -n "$SEE" ] && for p in $SEE; do echo "-- $p"; tzp read $p | grep -v "^ *$" | cat -v | cut -c1-150; done; return 1; fi; sleep 0.05; done; echo "ok   $1"; }
end() { tzp bus stop; tzp emacs stop; [ -n "$XP" ] && kill $XP 2>/dev/null; kill $W $T $X 2>/dev/null; wait; [ -n "$KEEP" ] && echo "kept: $S" || rm -rf "$S"; }
trap end EXIT
Xvfb -displayfd 3 -screen 0 1400x900x24 3>"$S/display" 2>/dev/null & X=$!
mkdir "$S/cfg/tezcatlipoca"; echo '{"panels": {"lit": {"glow": "#00ff00"}, "badlit": {"glow": "no-colour"}, "framed": {"frame": "#0000ff"}}}' >"$S/cfg/tezcatlipoca/config.json"
echo '.said { background: #ff00ff; }' >"$S/cfg/tezcatlipoca/style.css"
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
# light around the letters: green that no letter has, and the panel still black
green() { tzp shot "$S/lit.png" >/dev/null && magick "$S/lit.png" -fuzz 12% -fill white -opaque '#004000' -fill black +opaque white -format '%[fx:int(mean*w*h)]' info:; }
dark=$(green); tzp skin add 2 lit >/dev/null; tzp send lit 'echo WWWWWWWWWWWWWWWWWWWWWWWW'
check "a colour around the letters" '[ $(green) -gt $((dark + 50)) ]'; tzp skin! del lit >/dev/null
check "no such colour is said, nothing changes" 'tzp skin add 2 badlit 2>&1 | grep -q "no colour no-colour" && ! tzp panels | grep -q badlit'
# colours: a panel's own (skin color), a kind's in the settings, yours in style.css
many() { tzp shot "$S/c.png" >/dev/null && magick "$S/c.png" -fuzz 8% -fill white -opaque "$1" -fill black +opaque white -format '%[fx:int(mean*w*h)]' info:; }
check "style.css over the window's" '[ $(many "#ff00ff") -gt 5000 ]'
tzp focus shell; orange=$(many "#ff8800"); tzp skin color edit frame "#ff8800" >/dev/null; check "skin color: a frame" '[ $(many "#ff8800") -gt $((orange + 1000)) ]'
check "and it stays in the skin" 'tzp skin save colours >/dev/null && grep -q "\"frame\": \"#ff8800\"" $S/state/tezcatlipoca/skins/colours.json'
tzp skin color edit frame none >/dev/null; check "none: the window's again" '[ $(many "#ff8800") -lt $((orange + 50)) ]'
check "no such colour is refused" 'tzp skin color edit frame nocolour 2>&1 | grep -q "no colour nocolour"'
was_shell=$(pid shell); tzp skin color shell text "#ff2020" >/dev/null; tzp send shell 'echo WWWWWWWWWWWWWWWWWWWWWWWWWWWWWW'
check "a terminal's letters, and what runs in it goes on" '[ $(many "#ff2020") -gt 300 ] && [ "$(pid shell)" = "$was_shell" ]'; tzp skin color shell text none >/dev/null
# a grid under a terminal's letters (tzp grid, skin under): the letters' cell, the grid's cells as many as the letters'
cell=$(tzp panels | python3 -c 'import json,sys; print(*json.load(sys.stdin)["shell"]["cell"])')
check "a terminal says its letter's cell" '[ -n "$cell" ] && [ "${cell% *}" -gt 3 ]'
mkdir -p "$S/grid"; cyan=$(many "#00ffff"); TZP_PANEL=shell tzp grid make "$S/grid/g.svg" --style lines --colour "#00ffff" -k >/dev/null 2>&1
check "tzp grid make: a terminal's cell, kept with -k" 'tzp grid size "$S/grid/g.svg" | grep -q "\"w\": ${cell% *}," && [ "$(killring get 1)" = "$S/grid/g.svg" ] || [ "$(killring get 2)" = "$S/grid/g.svg" ]'
was_shell=$(pid shell); tzp skin under shell "$S/grid/g.svg" >/dev/null
check "skin under: the grid under the letters, what runs goes on" '[ $(many "#00ffff") -gt $((cyan + 2000)) ] && [ "$(pid shell)" = "$was_shell" ]'
[ -n "$SHOT" ] && { tzp send shell 'echo "|ab|cd|  12345 漢字"'; sleep 0.5; tzp shot "$SHOT-grid.png" >/dev/null; }
check "only a whole path, and a picture there" 'tzp skin under shell g.svg 2>&1 | grep -q "whole path" && tzp skin under shell /no/g.svg 2>&1 | grep -q "no picture"'
echo '<svg xmlns="http://www.w3.org/2000/svg" width="40" height="40"><rect width="40" height="40" fill="#00ffff"/></svg>' > "$S/grid/one.svg"
tzp skin under shell "$S/grid/one.svg" >/dev/null; check "a picture not a grid: once, in the corner" 'n=$(many "#00ffff"); [ $n -gt $((cyan + 500)) ] && [ $n -lt $((cyan + 2400)) ]'
tzp skin under shell "$S/grid/g.svg" >/dev/null; tzp grid del "$S/grid/g.svg" >/dev/null
check "tzp grid del: only a grid, and the panel as it was" 'tzp grid del "$S/grid/one.svg" 2>&1 | grep -q "not a grid" && tzp skin under shell none >/dev/null && [ $(many "#00ffff") -lt $((cyan + 50)) ] && [ ! -e "$S/grid/g.svg" ]'
# a canvas: an editor (here cat, which shows what it is typed) over a grid of its cell, the table of its objects beside it
tzp grid canvas "$S/canvas/c.txt" --editor "sh -c 'exec cat'" --at 2 -k >/dev/null 2>&1
check "tzp grid canvas: the file, a grid of its cell under it, its objects beside, kept with -k" 'tzp panels | grep -q "\"canvas-c_txt\"" && tzp panels | grep -q "\"objects-c_txt\"" && ls "$S/cache/tezcatlipoca/grids/" | grep -q "x.*\.svg" && [ "$(killring get 1)" = "$S/canvas/c.txt" ] || [ "$(killring get 2)" = "$S/canvas/c.txt" ]'
check "the grid under the canvas" 'tzp skin save canvas >/dev/null && grep -q "\"under\": \"$S/cache/tezcatlipoca/grids/" $S/state/tezcatlipoca/skins/canvas.json'
printf 'a b\nc' | TZP_PANEL=canvas-c_txt tzp group objects="$S/canvas/c.txt.objects.jsonl" col=3 row=2 cols=4 rows=2 name=box >/dev/null
check "tzp group: an object in the file, its table reads again by itself" 'grep -q "\"text\":\"a b\\\\nc\"" "$S/canvas/c.txt.objects.jsonl" && tzp read objects-c_txt | grep -q "box"'
tzp focus objects-c_txt; xdotool key Return
check "Enter on an object: the editor there, at its first cell" 'tzp read canvas-c_txt | grep -q "normal! 2G3|"'
tzp focus objects-c_txt; xdotool key alt+d
check "Alt+d: the object taken away" '! grep -q box "$S/canvas/c.txt.objects.jsonl" && ! tzp read objects-c_txt | grep -q box'
[ -n "$SHOT" ] && { cat "$S/canvas/c.txt.objects.jsonl" > "$SHOT-objects.txt"; tzp read objects-c_txt > "$SHOT-objects-table.txt"; tzp read canvas-c_txt > "$SHOT-canvas.txt"; }
tzp skin! del objects-c_txt >/dev/null; tzp skin! del canvas-c_txt >/dev/null
tzp skin add 2 framed >/dev/null; check "a kind's frame in the settings" '[ $(many "#0000ff") -gt 1000 ]'; tzp skin! del framed >/dev/null
tzp skin add 2 shell >/dev/null; check "skin add" 'tzp read shell2 | grep -q "\$"'
tzp skin switch hor 1 2 >/dev/null; check "what runs goes on through it all" '[ "$(pid shell)" = '"$was"' ] && tzp read shell | grep -q FAIL'
tzp send shell2 "sleep 600"; check "a busy panel is not closed" 'tzp skin del shell2 2>&1 | grep -q "something runs"'
tzp skin! del shell2 >/dev/null; check "skin! del closes it" '! tzp panels | grep -q shell2'
check "an editor is not closed either" 'tzp skin del edit 2>&1 | grep -q "kak runs"'
tzp skin read mine >/dev/null; check "skin read: the sizes saved, without the zoom" 'tzp skin | grep -q "^h 1,3 | edit:3 shell:2 | picture:2 table:3" && [ "$(pid shell)" = '"$was"' ]'
win=$(xdotool search --name "^tezcatlipoca$" | tail -1); xdotool windowfocus --sync "$win"
if command -v xipe >/dev/null; then       # your Xipe Totec's program, with a store, a port and a project of its own
  mkdir -p "$S/xipe" "$S/calc/lib"; printf 'defmodule Calc.MixProject do\n  use Mix.Project\n  def project, do: [app: :calc, version: "0.1.0"]\nend\n' >"$S/calc/mix.exs"
  printf 'defmodule Calc do\n  def add(a, b), do: a + b\n\n  def twice(a), do: a * 2\nend\n' >"$S/calc/lib/calc.ex"
  xipe choice project "$S/calc" >"$S/xipe.log" 2>&1 && xipe scan >>"$S/xipe.log" 2>&1
  xipe start >>"$S/xipe.log" 2>&1 &
  check "Xipe Totec of its own" '[ -s $S/xipe/session.json ] && tzp xipe version' || tail "$S/xipe.log"
  XP=$(python3 -c "import json;print(json.load(open('$S/xipe/session.json'))['os_pid'])")
  node() { tzp xipe do card/list >/dev/null; tzp xipe show | awk -v f="$1" '$1=="node" && $3==f {print $2}'; }
  add=$(node Calc.add/2); twice=$(node Calc.twice/1)
  tzp xipe do effect/propose "id=$add" effect=pure 'reason=only + [31mred' >/dev/null; tzp xipe do effect/propose "id=$twice" effect=pure reason=mult >/dev/null
  tzp skin! read xipe >/dev/null; export -f node; effect() { tzp xipe show | grep -q "$1  effect=$2"; }; export -f effect
  SEE="edit classes functions rows"
  # before any key: the panels must be at this test's project, or nothing more is done
  check "the panels reach the test's own project" 'tzp read xipe | tr -d "\n" | grep -qF "$S/calc"' || { echo "STOP: not the test's project"; exit 1; }
  check "the classes waiting, in VisiData" 'tzp read classes | grep -q "Calc.add/2.*proposed.*only +" && tzp read functions | grep -q Calc.twice'
  at_editor() { rm -f "$S/at"; echo "eval -client tzp %{ nop %sh{ echo \"\$kak_buffile:\$kak_cursor_line\" >'$S/at' } }" | kak -p "tzp-$W"; sleep 0.1; cat "$S/at"; }
  tzp focus classes; tzp send classes "$(printf '\r')" enter=false; check "Enter opens the definition" 'at_editor | grep -q "/calc/lib/calc.ex:2$"'
  key() { tzp send "$1" "$(printf "$2")" enter=false; }
  key functions '\033n'; check "Alt+n asks each argument" 'tzp read functions | grep -q "argument 1 of 2"'; key functions '20\r'
  check "and the next" 'tzp read functions | grep -q "argument 2 of 2"'; key functions '22\r'; check "a new calc row" 'tzp xipe show | grep -q "Calc.add/2  args=.\"20\", \"22\""'
  key rows '\022'; check "the rows, asked again" 'tzp read rows | grep -q "Calc.add/2 (20, 22) → (not evaluated)"'
  key rows '\033e'; check "a class only proposed is not evaluated" 'tzp read rows | grep -qi "not evaluated:"' && check "nor its row" '! tzp xipe show | grep "^row" | grep -qF "]  42"'
  key classes '\033a'; check "approving asks first" 'tzp read classes | grep -q "approve Calc.add/2 as pure"'
  key classes 'n'; tzp xipe do effect/propose "id=$add" effect=reads 'reason=another' >/dev/null
  check "no is no" '! tzp read classes | grep -q "approve Calc.add/2 as"'
  key classes '\033a'; check "asked again" 'tzp read classes | grep -q "approve Calc.add/2 as pure"'; key classes 'y'
  check "a proposal changed since is not approved" 'tzp read classes | grep -q "changed since"'; check "it waits still" 'tzp xipe do card/list | grep -q "another"'
  key classes '\022'; check "seen again" 'tzp read classes | grep -q another'
  key classes '\033a'; check "asked as it is now" 'tzp read classes | grep -q "approve Calc.add/2 as reads"'; key classes 'y'
  check "approved by a person: it waits no more" '! tzp read classes | grep -q "Calc.add/2.*another" && tzp read classes | grep -q "Calc.twice"'
  key rows '\033e'; check "and its row is evaluated" 'tzp read rows | grep -q "(20, 22) → 42"'
  tzp skin add 2 table >/dev/null; tzp spawn panel=table cmd="tzp table xipe:record/discard all=true"
  tzp focus table; tzp skin zoom >/dev/null
  check "a method that throws away is no table" 'tzp read table | tr -d "\n" | grep -q "not shown as a table"'
  tzp xipe version >"$S/v"; tzp send xipe version; check "the dialogue in its panel" 'tzp read xipe | grep -qF "$(head -1 $S/v)"'
  [ -n "$SHOT" ] && tzp shot "$SHOT-xipe.png" >/dev/null
  tzp skin! read mine >/dev/null; SEE=
else
  echo "--   no xipe on PATH: its tables are not checked"
fi
F12=96   # its keycode: by name, xdotool presses Alt with it on this keyboard
xdotool key $F12 colon; xdotool type "skin main 1,1"; xdotool key Return; check "typed in the line" 'tzp skin | grep -q "^h 1,1"'
xdotool type "skin equal"; xdotool key Return; check "the line keeps the keys for the next" 'tzp skin | grep -q "edit:1 shell:1\|picture:1 table:1"'
xdotool key Up Up Return; xdotool key Escape $F12 z; check "its past, and the lead key's z" 'tzp skin | grep -q ":10"'
xdotool key $F12 z; check "z again" '! tzp skin | grep -q ":10"'
last() { tzp read "$1" | grep -v "^ *$" | tail -1; }      # the screen's last line with something on it
tzp send shell 'clear; echo pick""me'; check "a word to copy" '[ "$(tzp read shell | head -1)" = pickme ]'
check "nothing selected is said" 'tzp selection shell 2>&1 | grep -q "nothing is selected"'
tzp focus shell; set -- $(rect shell); xdotool mousemove $(( $1 + 25 )) $(( $2 + 27 )) click --repeat 2 --delay 60 1
check "the selected text" '[ "$(tzp selection shell)" = pickme ]'
xdotool key $F12 y; check "the lead key's y: into the kill ring" '[ "$(killring get)" = pickme ]'
killring add "$(printf 'echo two\necho lines')"; killring add 'echo pas""ted'
xdotool key $F12 p; check "the lead key's p pastes the newest" 'tzp read shell | grep -qF "echo pas\"\"ted"'; xdotool key Return; check "and only Return runs it" 'tzp read shell | grep -qx pasted'
xdotool key $F12 v; check "the desktop's clipboard has it too" 'last shell | grep -q "pickme$"'; xdotool key ctrl+u
tzp skin add 1 killring >/dev/null; check "the kill ring as a panel" 'tzp read killring | grep -q "echo two⏎echo lines"'
floats() { python3 -c "import sys;sys.path.insert(0,'$A');from tzp.bus import Remote;print(Remote().ask('float'))"; }
tzp focus killring; xdotool key f; check "killring's f: the text whole over the window" 'floats | grep -q "killring: [0-9]* letters"'
xdotool key q; check "and q closes it, the kill ring still there" '[ "$(floats)" = None ] && tzp read killring | grep -q "echo two"'
printf 'one\ntwo' | tzp float said >/dev/null; check "tzp float" 'floats | grep -q "said: 7 letters"'; xdotool key Escape; check "Escape closes it" '[ "$(floats)" = None ]'
[ -n "$SHOT" ] && tzp shot "$SHOT-killring.png" >/dev/null
tzp focus shell; tzp focus killring; xdotool key P; check "taken from it, pasted where you came from" 'last shell | grep -qF "echo pas\"\"ted" && tzp panels | python3 -c "import json,sys;sys.exit(not json.load(sys.stdin)[\"shell\"][\"here\"])"'
check "and removed" '! killring list | grep -q pas'; xdotool key ctrl+u; tzp skin! del killring >/dev/null
printf given | tzp paste shell; check "tzp paste" 'last shell | grep -q given'; xdotool key ctrl+u
killring add copied-now; tzp shot -k "$S/k.png" >/dev/null; tzp launch -k --at 2 sh -c 'exec sleep 600' >/dev/null
check "-k: the paths kept behind the text copied, in their order" '[ "$(killring get 1)" = copied-now ] && [ "$(killring get 2)" = "$S/k.png" ] && [ "$(killring get 3)" = "$PWD" ]'
killring add copied-again; tzp skin save -k kept >/dev/null
check "-k after a copy: second again" '[ "$(killring get 2)" = "$S/state/tezcatlipoca/skins/kept.json" ]'; tzp skin! del sh >/dev/null
set -- $(rect edit); xdotool mousemove $(( $1 + $3 + 2 )) 300 mousedown 1 mousemove_relative -- -200 0 mousemove_relative -- -100 0 mouseup 1
check "a border dragged" '[ $(wide edit) -lt 450 ]'
[ -n "$SHOT" ] && tzp shot "$SHOT-skin.png" >/dev/null
# folding, Tab, the third level, the skin of all, the panels' table and the dictionary
tzp focus shell; xdotool key $F12 f; check "the lead key's f folds the panel here" 'tzp skin | grep -q " shell:[0-9]*~"'
xdotool key $F12 colon; xdotool type "skin unf"; xdotool key Tab; xdotool type "sh"; xdotool key Tab Return
check "Tab completes skin's words and the panels" '! tzp skin | grep -q "~"'; xdotool key Escape
tzp skin add 1,2,2 shell >/dev/null
check "a third level: 1,2,2 beside 1,2" '[ "$(rect shell | cut -d" " -f2)" = "$(rect shell2 | cut -d" " -f2)" ] && tzp panels | grep -q "\"place\": \"1,2,2\""'
tzp skin! del shell2 >/dev/null
tzp skin! read all >/dev/null
check "the skin of all: the folded ones are not started" 'tzp panels | python3 -c "import json,sys;p=json.load(sys.stdin)[\"claude\"];sys.exit(not (p[\"kind\"]==\"later\" and p[\"fold\"] and p[\"place\"]==\"1,2,2\"))"'
check "the panels' table" 'tzp read panels | grep -q "claude.*folded"'
tzp focus dictionary; check "a folded one goes when focused, and starts" 'tzp read dictionary | grep -q "catalogue.*the panels"'
place() { tzp panels | python3 -c "import json,sys;print(json.load(sys.stdin)['$1']['place'])"; }
was=$(pid shell); tzp skin move shell 2,1 >/dev/null; check "skin move: there, and what runs in it goes on" '[ "$(place shell)" = 2,1 ] && [ "$(pid shell)" = "$was" ]'
tzp focus panels; xdotool type --delay 30 '/^citl$'; xdotool key Return; xdotool type --delay 30 'll'; xdotool key e End ctrl+u; xdotool type --delay 30 '1,1,2'; xdotool key Return
check "a place edited in the panels' table: moved there" '[ "$(place citl)" = 1,1,2 ]'
hidden() { tzp panels | python3 -c "import json,sys;sys.exit(not json.load(sys.stdin)['$1']['hidden'])"; }
kak=$(pid edit); tzp skin hide edit >/dev/null; check "skin hide: out of the window, what runs in it goes on" 'hidden edit && [ "$(pid edit)" = "$kak" ] && ! tzp skin | grep -q " edit:"'
tzp focus edit >/dev/null; check "focused, a hidden one is shown again" '! hidden edit && tzp skin | grep -q " edit:" && [ "$(pid edit)" = "$kak" ]'
tzp skin hide edit >/dev/null; tzp skin show edit 2,1 >/dev/null; check "skin show at a place" '[ "$(place edit)" = 2,1 ]'
tzp skin add 2 shell >/dev/null; tzp send shell2 "sleep 600"; check "a busy one says halt" 'tzp skin del shell2 2>&1 | grep -q "halt shell2"'
tzp halt shell2 >/dev/null; check "halt: what runs in it ends, the panel stays" '[ "$(pid shell2)" = None ] && tzp read shell2 | grep -q "(ended"'
tzp skin del shell2 >/dev/null; check "and then skin del closes it" '! tzp panels | grep -q shell2'
[ -n "$SHOT" ] && tzp shot "$SHOT-all.png" >/dev/null
tzp skin! read mine >/dev/null
# a witness work: a witness of this test's own (only what tzp asks of it: locate, pane, flow)
cat >"$S/bin/witness" <<J
#!/bin/sh
case "\$1" in
  locate) echo '{"version":1,"work":"'\$2'","steps":[{"n":1,"target":"a","msg":"start a","status":"todo","next":{"done":2}},{"n":2,"target":"b","msg":"check b","status":"todo","next":{}}],
          "targets":{"a":{"cmd":["witness","pane","'\$2'","a"]},"b":{"cmd":["witness","pane","'\$2'","b"]}}}' ;;
  pane) echo "target-\$2-\$3"; exec sleep 600 ;;
  tui) echo "tui-\$2"; exec sleep 600 ;;
  flow) echo "\$*" >>"$S/flow.log"; echo '{"work":"lean","step":1,"status":"done","next":2,"sent":false}' ;;
esac
J
chmod +x "$S/bin/witness"
tzp work lean >/dev/null
check "a work: its steps, its first target open, the other folded and not started" 'tzp read flow-lean | grep -q "1.*○.*a" && tzp read w-lean-a | grep -q target-lean-a && tzp panels | python3 -c "import json,sys;sys.exit(json.load(sys.stdin)[\"w-lean-b\"][\"kind\"] != \"later\")"'
tzp send flow-lean "$(printf '\033d')" enter=false
check "Alt+d: witness flow, then the step it leads to, its target there" 'grep -q "flow lean 1 done" $S/flow.log && tzp read w-lean-b | grep -q target-lean-b && tzp skin | grep -q "w-lean-a:[0-9]*~"'
tzp work deep >/dev/null; check "a second work beside it, with panels of its own" 'tzp read w-deep-a | grep -q target-deep-a && tzp read flow-deep | grep -q "1.*a"'
tzp witness lean >/dev/null; tzp witness deep 3 >/dev/null
check "witness tui of two works, a panel each" 'tzp read witness-lean | grep -q tui-lean && tzp read witness-deep | grep -q tui-deep'
tzp launch sh -c 'echo launched-one; exec sleep 600' >/dev/null; tzp launch --at 1 sh -c 'echo launched-two; exec sleep 600' >/dev/null
check "tzp launch: any program in a panel of its own, named after it" 'tzp read sh | grep -q launched-one && tzp read sh2 | grep -q launched-two && tzp panels | grep -q "\"place\": \"1,"'
[ -n "$SHOT" ] && tzp shot "$SHOT-work.png" >/dev/null
tzp skin! read mine >/dev/null
# the bus goes on without the window
printf '{"columns":["id","input","line","wait","auto","status","note"],"rows":[["1","t","publish a"],["2","shell","echo x;e","0.2"],["3","t","publish b"]]}' >"$S/b3.json"
st() { python3 -c "import json;print(*[r[5] or '-' for r in json.load(open('$S/b3.json'))['rows']])"; }
check "the bus says what it has" 'tzp bus | grep -q "a window"'
tzp bus stop; check "a bus stopped is gone" "! [ -S $TZP_SOCKET ]"; check "the bus ended: the window says so and goes on" 'kill -0 $W && ! [ -S $TZP_SOCKET ]'; tzp bus start >/dev/null
check "and the window is there again" 'tzp panels'
kill $W; wait $W 2>/dev/null; check "the window closed, the bus not" 'tzp bus | grep -q "no window"'
check "asked for a panel, it says there is no window" 'tzp panels 2>&1 | grep -q "no window is running"'
check "an intent without a window" 'tzp intent magit.changed-files | grep -q section'
tzp run "$S/b3.json" >/dev/null 2>&1; check "a terminal's row waits for a window" '[ "$(st)" = "done - -" ]'
tzp window --cwd "$S/repo" >>"$S/window.log" 2>&1 & W=$!
check "a window again, the same bus" 'tzp panels'; tzp run "$S/b3.json" >/dev/null; check "and the book goes on from there" '[ "$(st)" = "done done done" ]'
check "no error in the bus" '! grep -E "\[error\]|\*\*" $S/state/tezcatlipoca/bus.log' || tail -20 "$S/state/tezcatlipoca/bus.log"
check "no error in the window" '! grep -E "Traceback|Error|CRITICAL|WARNING|panicked" $S/window.log' || grep -v Fontconfig "$S/window.log" | tail -20
exit $bad
