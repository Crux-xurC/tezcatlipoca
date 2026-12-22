# Structure

Principles, the division of responsibilities (check a new file against it), and the index of decisions. A decision itself
(what, why, what was not chosen) is written once, in the record of its main file in [`files/`](files/index.md); this
document only points there.

## Principles

1. **The bus carries, it does not interpret.** Requests and answers pass through it as they are; meaning belongs to whoever
   asked and whoever answers (the window, a tool, Emacs, Xipe Totec).
2. **The window is one client of the bus.** What only a window can do (terminals, pictures, the skin) it takes on with
   `provide`; everything else is the bus's, so the window could be written in another language.
3. **Programs, not features.** What is not a window's job is a program of its own that needs neither the window nor Nix
   (`juncture`, `killring`, a tool): how an editor calls it is the person's to write.
4. **A panel is a view of a program.** Moving, resizing, folding, hiding, recolouring never restart what runs in it; ending
   it is a separate, explicit act (`halt`, `skin!`).
5. **Pure where it can be.** The skin is a value changed by lines; the window compares before and after and draws.
6. **Nothing is read from human-readable text.** Structure comes from declared formats (a tool's file, an intent's
   declaration, a grid's `data-tzp-grid`), never from parsing what a program prints.

## Division of responsibilities

| Part | Language | Owns | Never does |
|---|---|---|---|
| `app/bus/` | Elixir | the socket and the WebSocket, who hears what, the verbs that need no window, lines, books, tools, intents, Xipe Totec, the kill ring's `-k`, grid objects | draw, hold a terminal |
| `app/window/` | Rust (GTK 4, VTE, librsvg) | the panels, the skin carried out, keys and the input line, pictures, colours | keep copied text, read files a tool should compute |
| `app/tzp/` | Python | the `tzp` command: starts the bus and the window, turns a shell's words into bus requests, VisiData sheets | keep state of its own (the bus does) |
| `app/tools/` | Python (stdlib) | `juncture`, `killring`: small programs of their own | depend on the window or the bus |
| `app/visidata/`, `app/emacs/` | Python, Elisp | the glue VisiData and Emacs load | — |
| `app/layouts/`, `app/scenes/` | JSON, SVG, PNG | the shipped settings, skins and pictures | — |
| `flake.nix`, `nix/` | Nix | the package, the dev shell, the checks, the environment a panel gets | — |

Inside the window, one Rust module a concern; a module longer than about 400 lines is split into a directory of files by
concern ([D-module-split](files/app-window-src-window.md#d-module-split)).

## Decisions

| Decision | In short | Record |
|---|---|---|
| D-window-alone | since 0.3 this repository is the GTK window alone, managed with Nix; the Poca packaging is gone | [flake.nix](files/flake.nix.md#d-window-alone) |
| D-env-before | a panel's program gets the environment from before the Nix wrapper (`TZP_ENV_BEFORE`) | [flake.nix](files/flake.nix.md#d-env-before) |
| D-crane | the window's crates built once as their own derivation; tests in `nix flake check`, not each install | [flake.nix](files/flake.nix.md#d-crane) |
| D-bus-carries | JSON lines, one request one answer; `provide` lets a window take verbs on | [tzp_bus.ex](files/app-bus-lib-tzp_bus.ex.md#d-bus-carries) |
| D-bus-outlives | the bus and a running book go on when the window closes | [tzp_bus.ex](files/app-bus-lib-tzp_bus.ex.md#d-bus-outlives) |
| D-ws-token | WebSocket on 127.0.0.1 only, with a per-start token beside the socket | [ws.ex](files/app-bus-lib-ws.ex.md#d-ws-token) |
| D-tools-compute | tools compute, the bus carries; three modes; params typed from words | [tools.ex](files/app-bus-lib-tools.ex.md#d-tools-compute) |
| D-keep | `-k` keeps a path second in the kill ring, behind the text copied | [keep.ex](files/app-bus-lib-keep.ex.md#d-keep) |
| D-book-facts | a book's status records only facts (sent, done, a prefix seen …) | [book.ex](files/app-bus-lib-book.ex.md#d-book-facts) |
| D-intents-as-is | tezcatl's intent declarations read as they are, run by `emacsclient --eval` | [intents.ex](files/app-bus-lib-intents.ex.md#d-intents-as-is) |
| D-xipe-direct | Xipe Totec asked over its own WebSocket, no relay; a line goes as `input`, unread | [xipe.ex](files/app-bus-lib-xipe.ex.md#d-xipe-direct) |
| D-grid-objects | a canvas's objects: JSON lines beside it, one writer (the bus), said on `grid/objects` | [grid.ex](files/app-bus-lib-grid.ex.md#d-grid-objects) |
| D-grid-cell | a grid is an SVG of one cell, its size written in it (`data-tzp-grid`) | [grid.py](files/app-tzp-grid.py.md#d-grid-cell) |
| D-skin-pure | the skin is a value changed by lines; the window diffs and draws | [skin](files/app-window-src-skin.md#d-skin-pure) |
| D-three-levels | lines, places, parts, by whole-number ratios; a place is `line,order,part` | [skin](files/app-window-src-skin.md#d-three-levels) |
| D-runs-on | a panel's program goes on through every change of the skin; closing a busy one is refused | [window](files/app-window-src-window.md#d-runs-on) |
| D-later | a panel folded before it was opened is not made until it is opened | [window](files/app-window-src-window.md#d-later) |
| D-colours | colours from the narrowest: the panel's own, its kind's, the window's, `style.css` | [window](files/app-window-src-window.md#d-colours) |
| D-no-text-kept | the window keeps no copied text; copy and paste go through commands | [window](files/app-window-src-window.md#d-no-text-kept) |
| D-module-split | a long module becomes a directory, split by concern | [window](files/app-window-src-window.md#d-module-split) |
| D-still-svg | librsvg draws; nothing in a picture moves except by events | [picture.rs](files/app-window-src-picture.rs.md#d-still-svg) |
| D-small-tools | `juncture` and `killring` are standalone programs, Python stdlib only | [tools](files/app-tools.md#d-small-tools) |

## Withdrawn

- The window in a browser page (tezcatl) packaged in Poca as a tarball without Nix: up to v0.2.2, gone in 0.3.0
  ([D-window-alone](files/flake.nix.md#d-window-alone)).
