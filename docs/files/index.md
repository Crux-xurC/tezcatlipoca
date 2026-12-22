# Files

Every file's role, in a line. A file with a record (→) has a page here, `<path with / as ->.md`: what it does, why it is
written that way, and the decisions homed in it. When a file is added, moved or split, change this list in the same commit.

## Top

| File | Role |
|---|---|
| `README.md` | what tezcatlipoca is, how to install and develop it |
| `VERSION` | the package's version (read by `flake.nix`) |
| `flake.nix` → [record](flake.nix.md) | the package, the window's crates (crane), the dev shell, the checks, the e2e runner |
| `nix/relay-packages.nix` | cowlib, ranch, cowboy, gun from Hex, for the bus's WebSocket |
| `docs/` | these documents: [`scope.md`](../scope.md), [`structure.md`](../structure.md), [`issues.md`](../issues.md), this index |
| `app/README.md` | the reference: keys, the skin's lines, the bus, tools, grids, settings, tests |

## The bus (`app/bus/`, Elixir)

| File | Role |
|---|---|
| `main.exs` | started by `bin/tzp-bus`; compiled beforehand in the package (`bus/ebin`) |
| `lib/tzp_bus.ex` → [record](app-bus-lib-tzp_bus.ex.md) | the bus: the socket, its messages, `provide`, the application |
| `lib/client.ex` | one connection; a writer of its own, so a slow reader holds nobody |
| `lib/hub.ex` | who hears which topics, who took on which verbs |
| `lib/verbs.ex` | the verbs the bus itself answers; anything else goes to the window |
| `lib/lines.ex` | a command line (`verb word key=value`), shell quoting, nothing expanded |
| `lib/ws.ex` → [record](app-bus-lib-ws.ex.md) | the WebSocket (cowboy), its token |
| `lib/tools.ex` → [record](app-bus-lib-tools.ex.md) | tools: declared programs whose verbs are the bus's |
| `lib/keep.ex` → [record](app-bus-lib-keep.ex.md) | `-k`: a path kept in the kill ring behind what was copied |
| `lib/grid.ex` → [record](app-bus-lib-grid.ex.md) | a canvas's objects: `group`, `ungroup`, the topic `grid/objects` |
| `lib/intents.ex` → [record](app-bus-lib-intents.ex.md) | tezcatl's intents, run by the Emacs without a window |
| `lib/book.ex` → [record](app-bus-lib-book.ex.md) | run_table without its panel: a book of lines and their statuses |
| `lib/runner.ex` | the one book that runs, as a process of its own |
| `lib/xipe.ex` → [record](app-bus-lib-xipe.ex.md) | Xipe Totec, a line as its `input` |
| `test/bus_test.exs` | the bus's tests |

## The window (`app/window/`, Rust)

| File | Role |
|---|---|
| `Cargo.toml`, `Cargo.lock` | gtk4, vte4, librsvg, serde_json, roxmltree, regex-lite |
| `src/main.rs` | options (`--skin`, `--cwd`), the GTK application |
| `src/window/` → [record](app-window-src-window.md) | the window: its state, open and close (`mod.rs`) |
| `src/window/bus.rs` | the picture of the start; what is heard from the bus; the verbs the window takes on |
| `src/window/skins.rs` | the skin carried out: saved, read, changed (the diff), colours and pictures painted |
| `src/window/panels.rs` | panels made, put on the board, found, focused, unfolded |
| `src/window/keys.rs` | the lead key, the input line, its past and completion, the dock's keys |
| `src/window/said.rs` | the status line, selection and paste, a text floating, a shot |
| `src/skin/` → [record](app-window-src-skin.md) | the skin as a value: its JSON, places, rectangles (`mod.rs`) |
| `src/skin/command.rs` | the `skin ...` lines and what they do |
| `src/skin/border.rs` | the border at a point, a border dragged |
| `src/skin/tests.rs` | the skin's tests, the skins shipped among them |
| `src/board.rs` | a GTK widget of its own laying the panels where the skin says; a border dragged |
| `src/term.rs` | a terminal panel: VTE, its program, its colours |
| `src/link.rs` | the window's end of the bus, on a thread of its own |
| `src/dock.rs` | the dock: a keyboard of what follows the lead key |
| `src/picture.rs` → [record](app-window-src-picture.rs.md) | a picture moved by events |
| `src/activity.rs` | `activity.json` versions 1 and 2: which events move which objects |
| `src/svg.rs` | an SVG's text with some objects' texts replaced |

## `tzp` (`app/tzp/`, Python) and around it

| File | Role |
|---|---|
| `app/bin/tzp`, `app/bin/tzp-bus` | the entrances: `python3 -m tzp`, the bus in the foreground |
| `app/bin/juncture`, `app/bin/killring` | links to `app/tools/` |
| `app/tzp/__main__.py` | the commands of `tzp`; starts the bus, then the window |
| `app/tzp/bus.py` | the other end of the bus; starting and stopping it |
| `app/tzp/intents.py` | intents asked of the bus; the Emacs without a window |
| `app/tzp/grid.py` → [record](app-tzp-grid.py.md) | `tzp grid make / size / del / canvas` |
| `app/tzp/tzp_sheets.py` | VisiData: `tzp:panels`, `tzp:verbs`, `grid:FILE` |
| `app/tzp/xipe.py`, `app/tzp/xipe_sheets.py` | Xipe Totec's dialogue and tables |
| `app/visidata/tzp_vd.py` | VisiData showing an intent's answer, its keys as `Alt+<key>` |
| `app/emacs/init.el` | the Emacs without a window that runs intents |
| `app/tools/` → [record](app-tools.md) | `juncture`, `juncture.kak`, `killring` |
| `app/layouts/` | `config.json` (settings and panel kinds), the skins `default`, `xipe`, `all` |
| `app/scenes/` | the picture of the start, the icon, Citlalpol's scene |
| `app/test/e2e.sh` | the whole window on a virtual display of its own |
| `app/test/test_*.py` | `tzp`'s core, juncture, killring |
