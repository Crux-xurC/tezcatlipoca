# app/window/src/window/

The window: the panels (terminals and pictures) as the skin says, the input line and the keys. It takes its verbs on at the
bus (`VERBS` in `mod.rs`), which brings it what others ask; what needs no window is the bus's.

| File | What |
|---|---|
| `mod.rs` | the state (`Window`, `Panel`, `Scene`), the shipped CSS, the verbs taken on, the environment a child gets, `open`, `close` |
| `bus.rs` | the picture of the start; what is heard (calls, topics); `verb`, the window's answer to each verb |
| `skins.rs` | the skin saved and read, `skin ...` carried out, the window's size, the diff that makes and ends panels, colours and pictures painted |
| `panels.rs` | a panel made from its spec, put on the board, found, focused, unfolded |
| `keys.rs` | the lead key and what follows it, the input line (its past, `Tab`), the dock |
| `said.rs` | the status line, selection and paste through commands, a text floating, a shot |

## D-runs-on

A panel is a view of a program: moving it, resizing it, folding, hiding, recolouring or putting a picture under it never
restarts what runs in it. `change` (in `skins.rs`) keeps every panel whose bare spec (`bare`: without ratio, fold, doc, under,
colours) is the same before and after, and makes or ends only the others. Ending one where something still runs is refused,
saying what would be lost (`Term::busy`), unless forced (`skin!`); `halt` ends the program and leaves the panel. Why: a
skin is changed often, a shell's history or an editor's buffers are not to be lost by it.

## D-later

A panel folded (or hidden) before it was ever opened is a `Panel::Later`: an empty box and its spec, nothing running. It is
made when it is first opened (its number after `F12`, a click on its bar, `focus`, `skin unfold`, a table spawned into it).
Why: the skin of all (`skin read all`) holds every panel there is, folded but a few, at the cost of the few.

## D-colours

Colours from the narrowest: a panel's own in the skin (`skin color`), then its kind's in the settings' `panels`, then the
window's; the whole look in `~/.config/tezcatlipoca/style.css`, GTK's CSS over the window's own. A panel's own colours are a
CSS provider of their own (`colours`), loaded over style.css; a terminal's letters go to VTE. Why: one place for each width
of choice, and a theme for all without touching each panel.

## D-no-text-kept

The window keeps no copied text. `F12 y` sends the selection to the command `"copy"` of the settings, `F12 p` and `F12 v` read
from `"paste"` (`killring` and the desktop's clipboard by default; `through` in `said.rs`). Why: the kill ring is a program of
its own any terminal, editor or shell can use ([D-small-tools](app-tools.md#d-small-tools)), and a password copied is in one
place the person controls.

## D-module-split

`window.rs` (≈1200 lines) became this directory, and `skin.rs` (≈1050) `src/skin/`, on 2026-12-22, by concern: one `impl
Window` (or `impl Skin`) block a file, the state and the helpers in `mod.rs`, each file `use super::*`. Methods used across
files are `pub(super)`. No behaviour changed. Why: a file a concern can be read whole; what changes together stays together.
Not chosen: traits or new types per concern — the window is one state, and splitting it would add indirection, not
clarity. A module past about 400 lines is split the same way.
