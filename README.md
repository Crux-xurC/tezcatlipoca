# tezcatlipoca

Terminals (VTE) and pictures (SVG) in one GTK 4 window, joined by one general bus: a development environment of panels without a
browser. The window is a program in Rust, the bus one in Elixir, the `tzp` command in Python; all of it is managed with Nix.

It is the window for what runs beside it: Emacs without a window (Magit and the like, as intents: `tzp intent ...`), Kakoune,
[Xipe Totec](https://github.com/Crux-xurC/xipe_totec) (its dialogue and tables), Citlalpol (its records move a picture),
[witness](https://github.com/Crux-xurC/witness) (a work laid out as panels: `tzp work`; `tzp witness WORK`, a panel a work), Claude Code, Codex, and your shell.

```sh
nix profile install github:Crux-xurC/tezcatlipoca     # tzp on PATH (or: nix run github:Crux-xurC/tezcatlipoca -- window)
tzp emacs start                    # an Emacs without a window, of its own
tzp window --skin all              # every panel there is, folded but a few
```

- **The skin**: the window divided in three levels (a place is line, order, part: `1,2,2`), by whole-number ratios; a panel can be
  folded to its name (a bar; a click opens it), and a folded one starts only when it is first opened. `skin ...` in the input line.
- **Tables**: `tzp:panels` (every panel: what it is, where, folded; Enter goes, a place edited moves it) and `tzp:verbs` (what the bus takes; Enter puts it in
  the line), in VisiData.
- **Keys**: `F12` then a key; the dock beside the input line is a keyboard of them. `Tab` completes in the line.
- **Your own programs**: `tzp launch CMD ...` puts one in a panel of its own; a kind of panel in your settings makes it one of
  `skin add`. `skin hide` takes a panel out of the window while it runs on, `halt` ends what runs in one.
- **Colours**: `skin color <panel> frame|bar|text|back|glow <colour>`, a kind's in the settings, the whole look in `style.css`.
- **A grid under the letters**: `tzp grid make W H PATH` (a cell's two numbers), `skin under PATH`: a terminal as a canvas of cells;
  `tzp grid canvas FILE`: an editor on it, its rectangles grouped into objects (a JSON line each) in a table beside it.
- **Tools**: a program of any language, declared in a file, whose verbs become the bus's (kept running, run once, or a WebSocket
  server); they compute, the bus carries. The bus takes a WebSocket too (127.0.0.1, with a token).

The window, its keys, the bus, the settings and the tests: [`app/README.md`](app/README.md). What is promised, how it is
divided and why: [`docs/scope.md`](docs/scope.md), [`docs/structure.md`](docs/structure.md), [`docs/files/`](docs/files/index.md).

## Developing

```sh
nix develop                                          # Rust, Elixir, Python, Kakoune, VisiData, and what the tests need
(cd app/window && cargo build --release)             # app/bin/tzp then runs the files here
app/test/e2e.sh                                      # the whole window on a virtual display of its own
nix flake check                                      # the package and its unit tests
```

## Before 0.3

Up to v0.2.2 this repository packaged tezcatl (the window in a browser page) in Poca as one tarball for Linux without Nix; those
tarballs stay in the Releases. That packaging is gone from here, and tezcatlipoca is now this window alone.

## License

MIT ([LICENSE](LICENSE)).
