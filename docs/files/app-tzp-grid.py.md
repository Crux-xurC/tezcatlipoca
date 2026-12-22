# app/tzp/grid.py

`tzp grid make [W H] PATH`, `size`, `del`, `canvas FILE`: grids to lay under a terminal's letters (`skin under`), and a canvas
of cells (an editor, a grid of its panel's cell under it, the table of its objects beside it).

## D-grid-cell

A grid is an SVG of one cell, W × H pixels, its two numbers written in it (`data-tzp-grid="W H"`); the window lays it again and
again from the corner of the first letter, any other picture once. Without W H it is the terminal's own letter's cell (`tzp
panels` says `"cell"`), so a grid made in a panel fits that panel's font. `del` removes only a grid. Why: a tool given the path
has the cell's size from the file alone and turns a point into a column and a row, with nothing parsed from a terminal's text.
A canvas's grids are made once a size, in `~/.cache/tezcatlipoca/grids/`. The objects grouped on a canvas:
[D-grid-objects](app-bus-lib-grid.ex.md#d-grid-objects).
