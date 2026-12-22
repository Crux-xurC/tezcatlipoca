# app/window/src/skin/

The skin: which panels the window holds, where, and how large. `mod.rs` holds the value (`Skin`, `Cell`, `Border`), its JSON,
places and rectangles; `command.rs` the `skin ...` lines; `border.rs` the mouse on a border; `tests.rs` the tests, the skins
shipped (`app/layouts/*.json`) among them. The words of every line: `HELP` in `mod.rs`, and `app/README.md` ("The skin").

## D-skin-pure

The skin is a value: a line changes this object only, and nothing else (no GTK, no files). The window compares the panels
before and after and draws ([D-runs-on](app-window-src-window.md#d-runs-on)). A line refused leaves the skin as it was.
Why: every line can be tested without a display, and the same words work from the input line, a shell after `tzp`, or a run
book's row.

## D-three-levels

The window is divided into lines along the main axis (`h`: columns side by side, `v`: rows) — primary; each line into places
across — secondary; and a place may be divided again along the main axis into parts — tertiary. All by whole-number ratios
(up to 1000; up to 26 lines). A place is `line,order,part` from 1; part 0 or none is a place not divided. A folded panel is
only its name bar (`BAR_X` across x, `BAR_Y` across y); a line or a place whose panels are all folded is folded itself. Why:
tezcatl's frame had two levels; a third lets a place hold a pair (an editor and its table) without a line of its own.

Saved as JSON in `~/.local/state/tezcatlipoca/skins/`:

```
{"name": "x", "axis": "h", "ratio": [3, 2], "columns": [[{"id": "shell", "ratio": 1, ...},
   {"ratio": 2, "parts": [{"id": "a", "ratio": 1}, {"id": "b", "ratio": 1, "fold": true}]}], ...], "hidden": [...]}
```
