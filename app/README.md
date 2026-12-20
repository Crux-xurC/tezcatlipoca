# The window without a browser (a trial)

Terminals (VTE) and pictures (SVG, librsvg) in one GTK 4 window, joined by one general bus. The window is a program in Rust, the bus one in Elixir. Nothing here is in the tarball
yet, and tezcatl in Poca is not changed by it.

```sh
nix run . -- emacs start                # an Emacs without a window, of its own (server name: tezcatlipoca)
nix run . -- window --cwd <project>     # --skin <name>: a saved skin
tzp tail citlalpol ~/.local/share/citlalpol/records     # in a terminal of the window: the records move the picture
```

`nix profile install .` puts `tzp` on PATH; in `nix develop`, `app/bin/tzp` runs the files here
(the window first: `cargo build --release` in `app/window`).

The input line is always shown. `F12`, then `:` the line, a number or `h` `j` `k` `l` a panel, `z` zoom and back, `=` equal sizes,
`y` `p` `v` copying (below);
in the line `Up` / `Down` its past, `Escape` back to the panel. `tzp` says the commands, `tzp verbs` what the bus takes.

## The bus

`tzp` starts it by itself, and it goes on when the window closes: a run book goes on too, up to its first row for a terminal, which waits
for the next run. `tzp bus status|stop|start`; its log is `~/.local/state/tezcatlipoca/bus.log`. It keeps the environment it was
started with: after changing `TEZCATL_HOME` or the like, `tzp bus stop`. A window started from a newer package replaces an older bus that nobody uses.

The window is one of its clients, which takes on the verbs only a window can do (`provide`), so it can be written in any language:
`bus/lib/tzp_bus.ex` says the messages.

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

Your settings (`lead`, `line`: `always` or `lead`, `font`, `glow`: a colour around white letters, such as `"#22b8ff"`, also in one panel of `panels`, `splash`: the picture of the start or `""`, `splash_seconds`, `panels`) go in `~/.config/tezcatlipoca/config.json`, over `layouts/config.json`.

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

## Small tools, for any editor

What tezcatl's `code_editor` does beyond an editor is not put into the window: it is a program of its own, which needs neither
the window nor Nix, and how an editor calls it is yours to write.

`tools/juncture` (one file, Python's standard library) keeps points of a file's whole text as a tree: `juncture point FILE [-m NOTE]`,
`back`, `forward`, `go FILE j3`, `tree`, `cat`, `diff`, `list`, `forget`. Moving keeps the edits made since as a point first. Unlike
tezcatl's, the points stay after a restart (`~/.local/state/juncture`), as plain text only you can read. `juncture -h` says the rest.

`tools/killring` (one file too) keeps the texts you copied: `killring add [TEXT]` (or stdin), `get [N]`, `list`, `rm N`, `clear`, and
`pick`, a list to choose from in a terminal. They are plain text only you can read (`~/.local/state/killring`), 100 at most: remove a
password copied. The window itself keeps none, it only passes them on:

| In the window | |
|---|---|
| `F12` `y` | the text selected in the terminal here goes to the kill ring and to the desktop's clipboard (`Shift` with the mouse selects in a program that takes the mouse) |
| `F12` `p` / `F12` `v` | the newest of the kill ring / the desktop's clipboard, pasted here |
| `skin add killring` | the list as a panel: `Enter` pastes into the terminal you came from, `P` also removes it, `D` removes it |
| `tzp selection [PANEL]`, `tzp paste [PANEL]` | the same two for your own scripts: the text on stdout, from stdin |

Another program in its place: `"copy"` and `"paste"` in your settings, such as `["xclip", "-sel", "c"]`. In Kakoune, `<a-|>killring add<ret>` and
`!killring get<ret>`; in VisiData, `options.clipboard_copy_cmd = "killring add"`.

For Kakoune there is also `tools/juncture.kak`, loaded by nothing: source it from your `kakrc` if you want it. `:juncture point`, `back`,
`forward`, `go j3` then work on the unsaved text, and `u` undoes them.

| Part | File |
|---|---|
| the bus: JSON lines on a Unix socket only you can open (`$XDG_RUNTIME_DIR/tezcatlipoca/bus.sock`); who hears what, and who took on which verbs | `bus/lib/tzp_bus.ex`, `client.ex`, `hub.ex`, `verbs.ex`; its other end: `tzp/bus.py` |
| a line: `send shell "make"`, `open lib/a.ex:12`, `table magit.branches`, `run book.json` | `bus/lib/lines.ex` |
| tezcatl's intents, read from its files (`TEZCATL_HOME`, else `~/my_app/tezcatl`), run with `emacsclient --eval` | `bus/lib/intents.ex`, `emacs/init.el` |
| an intent's table in VisiData: the declared keys are `Alt+<key>`, `Enter` opens the row's file | `visidata/tzp_vd.py` |
| run_table: tezcatl's books and templates; `input` is a terminal panel, or `t` for a line of the bus | `bus/lib/book.ex`, `runner.ex` |
| `activity.json` version 1, and 2 (`match`, `set`, `group`, `fly`) | `window/src/activity.rs`, `picture.rs`, `svg.rs` |
| the skin: sizes, places, its lines | `window/src/skin.rs`, `board.rs` |
| Xipe Totec: a line from the bus; its dialogue and rows; its tables | `bus/lib/xipe.ex`; `tzp/xipe.py`, `tzp/xipe_sheets.py` |
| the window: its keys and verbs, its terminals, its end of the bus | `window/src/window.rs`, `term.rs`, `link.rs`, `layouts/` |
| the commands of `tzp`; it starts the bus, then the window in its own place | `tzp/__main__.py` |

**Whoever can open the socket can type into your terminals**: it is for programs run as you, as your shell is.

Not there: task_table, markdown, Xipe Totec's graph as a picture, `insert-if` in a book, intents of the kind
`keys`. Git asking for a password fails, since nobody sees that Emacs (use an ssh agent).

Tests: `cargo test` in `window`, `python3 test/test_core.py`, `test/test_juncture.py`, `test/test_killring.py`, `elixir bus/test/bus_test.exs`; `nix run .#e2e` (a virtual display, an Emacs, a repository and, if `xipe` is on PATH, a Xipe Totec of its own; `app/test/e2e.sh` in `nix develop` for the files here).
