# Issues

Open issues, next steps and what is not decided. When one is settled, its decision goes to the record of its main file
(`files/…`, an anchor `d-…`) and a row in [`structure.md`](structure.md); the line here goes.

## Not there yet

- task_table, markdown panels, Xipe Totec's graph as a picture (tezcatl had them in the page).
- `insert-if` in a run book.
- Intents of the kind `keys` (they type into a browser panel; no meaning without one).

## Code

- `app/tzp/tzp_sheets.py` (≈400 lines) and `app/bus/lib/tools.ex` (≈340) are the longest files after the window's split
  ([D-module-split](files/app-window-src-window.md#d-module-split)); split them along the same lines when they grow.

## Not decided

- Whether the documents' environment-specific text (Nix, `~/my_app`) needs marking as tezcatl's does (`<!-- env:nix -->`):
  tezcatlipoca is Nix only since 0.3, so it is not marked.
