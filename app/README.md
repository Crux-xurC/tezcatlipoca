# The window without a browser (a trial)

Terminals (VTE) and pictures (SVG, librsvg) in one GTK 4 window, joined by one general bus. Nothing here is in the tarball
yet, and tezcatl in Poca is not changed by it.

```sh
nix run . -- emacs start                # an Emacs without a window, of its own (server name: tezcatlipoca)
nix run . -- window --cwd <project>     # --skin <name>: a saved skin
tzp tail citlalpol ~/.local/share/citlalpol/records     # in a terminal of the window: the records move the picture
```

`nix profile install .` puts `tzp` on PATH; in `nix develop`, `app/bin/tzp` runs the files here.

The input line is always shown. `F12`, then `:` the line, a number or `h` `j` `k` `l` a panel, `z` zoom and back, `=` equal sizes;
in the line `Up` / `Down` its past, `Escape` back to the panel. `tzp` says the commands, `tzp verbs` what the bus takes.

## The skin

Written as in tezcatl's frame, in the line, in a shell after `tzp`, or as a run book's row. A place is the line (column), then the
order in it, from 1. What runs in a panel goes on when it moves or changes its size; a border can be dragged.

| Line | |
|---|---|
| `skin main 1,2` / `skin sub 1,2 [line]` | the ratios of the lines / of the panels in one |
| `skin zoom [-m\|-s] [n]` / `skin unzoom` / `skin equal [-m\|-s]` | the panel here n times (10) the others / back / even |
| `skin axis h\|v` | lines as columns or as rows |
| `skin add [line [order]] <panel>` / `skin add line [n]` | a panel of `layouts/config.json` (`shell`, `claude`, `picture` ...) / an empty line |
| `skin del <panel>` / `skin del line [n]` | close it; refused while something runs in it (`skin!` closes it all the same) |
| `skin switch ver a b [line]` / `skin switch hor a b` | swap |
| `skin focus <panel>` / `x` / `x -` / `y` / `y -` | go there |
| `skin save [name]` / `skin read <name>` / `skin list` | kept in `~/.local/state/tezcatlipoca/skins/` |
| `skin window 1400x900\|max\|full\|normal` | the window itself |

Your settings (`lead`, `line`: `always` or `lead`, `font`, `splash`: the picture of the start or `""`, `splash_seconds`, `panels`) go in `~/.config/tezcatlipoca/config.json`, over `layouts/config.json`.

## Xipe Totec

`xipe start` runs apart from the window, and is asked directly (`ws://127.0.0.1:<port>/`: `TZP_XIPE_URL`, else the session
running, else `XIPE_TOTEC_PORT`, else 4200); tezcatl's relay is not needed for it. `skin read xipe` is a window of its tables, the
editor and its dialogue; `skin add functions` (`rows`, `classes`, `xipe`) puts one into the skin you have.

| Line | |
|---|---|
| `xipe <line>` | the line as it is, its quotes too: typed in the panel `xipe` if there is one, else its answer is said. `tzp xipe` alone is the dialogue |
| `table xipe:functions` | `Alt+n` a new calc row, `Alt+r` its rows, `Alt+c` classify |
| `table xipe:rows` | `Alt+e` evaluate, `Alt+i` change the arguments and evaluate, `Alt+x` remove |
| `table xipe:classes` | what waits for a person, with the agent's reason: `Alt+a` approves the row, or the rows selected, all or none, after a yes |
| `table xipe:<method> [name=value]` | the answer of a method that only reads |

`Enter` opens the definition, `Ctrl+R` asks again (a table does not follow changes by itself), `Alt+?` says the keys. If a class, its
reason or its place is no longer what the table shows, the approval is refused: ask again and read it.

| Part | File |
|---|---|
| the bus: JSON lines on a Unix socket only you can open (`$XDG_RUNTIME_DIR/tezcatlipoca/bus.sock`) | `tzp/bus.py` |
| a line: `send shell "make"`, `open lib/a.ex:12`, `table magit.branches`, `run book.json` | `tzp/lines.py` |
| tezcatl's intents, read from its files (`TEZCATL_HOME`, else `~/my_app/tezcatl`), run with `emacsclient --eval` | `tzp/intents.py`, `emacs/init.el` |
| an intent's table in VisiData: the declared keys are `Alt+<key>`, `Enter` opens the row's file | `visidata/tzp_vd.py` |
| run_table: tezcatl's books and templates; `input` is a terminal panel, or `t` for a line of the bus | `tzp/book.py` |
| `activity.json` version 1, and 2 (`match`, `set`, `group`, `fly`) | `tzp/activity.py`, `tzp/picture.py` |
| the skin: sizes, places, its lines | `tzp/skin.py` |
| Xipe Totec: its WebSocket, dialogue and rows; its tables | `tzp/xipe.py`, `tzp/xipe_sheets.py` |
| the window | `tzp/window.py`, `layouts/` |

**Whoever can open the socket can type into your terminals**: it is for programs run as you, as your shell is.

Not there: juncture, task_table, markdown, Xipe Totec's graph as a picture, `insert-if` in a book, intents of the kind
`keys`. Git asking for a password fails, since nobody sees that Emacs (use an ssh agent).

Tests: `python3 test/test_core.py`; `nix run .#e2e` (a virtual display, an Emacs, a repository and, if `xipe` is on PATH, a Xipe Totec of its own; `app/test/e2e.sh` in `nix develop` for the files here).
