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

Your settings (`lead`, `line`: `always` or `lead`, `font`, `panels`) go in `~/.config/tezcatlipoca/config.json`, over `layouts/config.json`.

| Part | File |
|---|---|
| the bus: JSON lines on a Unix socket only you can open (`$XDG_RUNTIME_DIR/tezcatlipoca/bus.sock`) | `tzp/bus.py` |
| a line: `send shell "make"`, `open lib/a.ex:12`, `table magit.branches`, `run book.json` | `tzp/lines.py` |
| tezcatl's intents, read from its files (`TEZCATL_HOME`, else `~/my_app/tezcatl`), run with `emacsclient --eval` | `tzp/intents.py`, `emacs/init.el` |
| an intent's table in VisiData: the declared keys are `Alt+<key>`, `Enter` opens the row's file | `visidata/tzp_vd.py` |
| run_table: tezcatl's books and templates; `input` is a terminal panel, or `t` for a line of the bus | `tzp/book.py` |
| `activity.json` version 1, and 2 (`match`, `set`, `group`, `fly`) | `tzp/activity.py`, `tzp/picture.py` |
| the skin: sizes, places, its lines | `tzp/skin.py` |
| the window | `tzp/window.py`, `layouts/` |

**Whoever can open the socket can type into your terminals**: it is for programs run as you, as your shell is.

Not there: juncture, task_table, markdown, Xipe Totec's tables and approval, `insert-if` in a book, intents of the kind
`keys`. Git asking for a password fails, since nobody sees that Emacs (use an ssh agent).

Tests: `python3 test/test_core.py`; `nix run .#e2e` (a virtual display, an Emacs and a repository of its own; `app/test/e2e.sh` in `nix develop` for the files here).
