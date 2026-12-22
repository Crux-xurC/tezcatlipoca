# Scope

What tezcatlipoca promises to work, what happens outside that, and what is planned. Each promise has one sentence of why,
and links to the record where it is decided (`files/…`, anchors `d-…`). Open issues: [`issues.md`](issues.md).

## How to read

A promise is what a person may rely on; a test watches most of them (`app/test/e2e.sh`, the unit tests). What happens
outside the promises is not a defect: it may still be raised as an issue, with the case that needs it.

## Promised

### The window

- **One GTK 4 window of terminals (VTE) and pictures (SVG)**, started by `tzp window`, one window at a time. Why: a development
  environment of panels without a browser ([D-window-alone](files/flake.nix.md#d-window-alone)).
- **The skin**: three levels of whole-number ratios (lines, places, parts); `skin ...` lines in the input line, in a shell
  after `tzp`, or a run book's row, all the same words. Why: tezcatl's frame, with one level more
  ([D-skin-pure](files/app-window-src-skin.md#d-skin-pure), [D-three-levels](files/app-window-src-skin.md#d-three-levels)).
- **What runs in a panel goes on** when it moves, changes its size, is folded, hidden or recoloured; closing a panel where
  something still runs is refused unless forced (`skin!`). Why: a panel is a view, not the program
  ([D-runs-on](files/app-window-src-window.md#d-runs-on)).
- **A panel folded before it was ever opened runs nothing** until it is opened. Why: the skin of all can hold every panel at
  no cost ([D-later](files/app-window-src-window.md#d-later)).
- **A program in a panel gets the person's environment**, not the one the Nix package made for GTK, with `TZP_SOCKET` and
  `TZP_PANEL` added. Why: a terminal must behave as the person's own ([D-env-before](files/flake.nix.md#d-env-before)).
- **Colours from the narrowest**: a panel's own (`skin color`), its kind's in the settings, the window's, `style.css`.
  ([D-colours](files/app-window-src-window.md#d-colours))
- **The window keeps no copied text**: `F12 y/p/v` go through the commands in the settings (`killring` by default).
  ([D-no-text-kept](files/app-window-src-window.md#d-no-text-kept))
- **Pictures move only by events** (`activity.json` versions 1 and 2); an SVG's scripts and animations never run.
  ([D-still-svg](files/app-window-src-picture.rs.md#d-still-svg))
- **A grid under a terminal's letters** (`tzp grid make`, `skin under`), and a canvas of cells whose rectangles are objects
  (`tzp grid canvas`, `group`, `ungroup`). ([D-grid-cell](files/app-tzp-grid.py.md#d-grid-cell),
  [D-grid-objects](files/app-bus-lib-grid.ex.md#d-grid-objects))

### The bus

- **JSON lines on a Unix socket only its owner can open**; it carries and reads no meaning into what it carries. A window in
  any language takes its verbs on with `provide`. ([D-bus-carries](files/app-bus-lib-tzp_bus.ex.md#d-bus-carries))
- **It goes on when the window closes**, and so does a running book, up to its first row for a terminal.
  ([D-bus-outlives](files/app-bus-lib-tzp_bus.ex.md#d-bus-outlives))
- **A WebSocket on 127.0.0.1 only, with the token beside the socket**, when `ws_port` is set.
  ([D-ws-token](files/app-bus-lib-ws.ex.md#d-ws-token))
- **Tools**: programs of any language declared in `~/.config/tezcatlipoca/tools/`, their verbs the bus's (resident,
  oneshot, server); an answer waits 30 s at most. ([D-tools-compute](files/app-bus-lib-tools.ex.md#d-tools-compute))
- **`-k`**: the path a command names kept second in the kill ring, on success only.
  ([D-keep](files/app-bus-lib-keep.ex.md#d-keep))
- **tezcatl's intents and books as tezcatl's files are**, run by an Emacs without a window; a book's status records facts only.
  ([D-intents-as-is](files/app-bus-lib-intents.ex.md#d-intents-as-is), [D-book-facts](files/app-bus-lib-book.ex.md#d-book-facts))
- **Xipe Totec asked directly** over its WebSocket; a line goes as its `input`, unread.
  ([D-xipe-direct](files/app-bus-lib-xipe.ex.md#d-xipe-direct))

### Around it

- **`juncture` and `killring`** are programs of their own: Python's standard library, no window, no Nix needed.
  ([D-small-tools](files/app-tools.md#d-small-tools))
- **Nix only**: `nix profile install`, `nix run`, `nix develop`, `nix flake check`. Linux x86_64.
  ([D-window-alone](files/flake.nix.md#d-window-alone), [D-crane](files/flake.nix.md#d-crane))

## Outside the scope

- Without Nix: the tarballs of before 0.3 (Poca and tezcatl's page) stay in the Releases, unmaintained.
- Another machine than Linux x86_64; another display server than what GTK 4 and VTE run on.
- Whoever can open the socket can type into your terminals: it is for programs run as you.
- Git asking for a password through the Emacs without a window (nobody sees it; use an ssh agent).
- An intent of the kind `keys`, or one that runs in a browser.

## Planned

What tezcatl had and this window has not yet (each would come back as a promise above): task_table, markdown, Xipe Totec's
graph as a picture, `insert-if` in a book. See [`issues.md`](issues.md).
