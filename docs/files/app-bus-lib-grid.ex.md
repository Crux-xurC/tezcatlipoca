# app/bus/lib/grid.ex

A canvas's objects: a rectangle of cells (`col`, `row` from 1, `cols` × `rows`), its name, its letters, the canvas and the panel
it was grouped in, a JSON line each in `FILE.objects.jsonl` beside the canvas FILE. The verbs `group` and `ungroup`.

## D-grid-objects

The bus is the only writer of a file of objects (one at a time), and says each change on the topic `grid/objects`
(`{"path", "id", "change"}`); the table `grid:FILE` reads again when it hears one. Why: the editor, the table and any script
may group at once; one writer keeps the file whole, and the topic lets every view follow without watching files. JSON lines
so an object is a line a person can read, append to or `grep`.
