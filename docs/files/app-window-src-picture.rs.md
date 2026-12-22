# app/window/src/picture.rs

A picture moved by events: an SVG drawn by librsvg, its objects changed by the rules of an `activity.json` (`activity.rs`:
version 1 as tezcatl's activity_map reads it; version 2 adds `match`, `set`, `group`, `fly`). `svg.rs` gives the SVG's text
with some objects' texts replaced, never writing the file. Events come over the bus (`activity`; `tzp tail` follows a file of
records, as Citlalpol's).

## D-still-svg

librsvg runs no script and no animation, so nothing in a picture moves by itself. The still part is drawn once into a texture
and again only when an object's look changes; what moves (a flying text, an object that pulses, blinks, travels or turns) is
taken out of the still part and drawn over it by GTK. Why: a picture is a view of events, and a file of any origin can be
shown without running what is in it.
