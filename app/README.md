# The window

Terminals (VTE) and pictures (SVG, librsvg) in one GTK 4 window, joined by one general bus. The window is a program in Rust, the bus one in Elixir.

```sh
nix run . -- emacs start                # an Emacs without a window, of its own (server name: tezcatlipoca)
nix run . -- window --cwd <project>     # --skin <name>: a saved skin
tzp tail citlalpol ~/.local/share/citlalpol/records     # in a terminal of the window: the records move the picture
```

`nix profile install .` puts `tzp` on PATH; in `nix develop`, `app/bin/tzp` runs the files here
(the window first: `cargo build --release` in `app/window`).

The input line is always shown. `F12`, then `:` the line, a number or `h` `j` `k` `l` a panel, `z` zoom and back, `=` equal sizes,
`f` fold the panel here, `y` `p` `v` copying (below), `?` these keys, `0` the dock shown or hidden. The dock beside the line is a keyboard of
them: after `F12` the keys that do something light up, the numbers say their panels, and a key clicked is the same as typed after `F12`.
In the line `Tab` completes (the verbs, skin's words, the panels, the kinds of panels, the skins), `Up` / `Down` its past (only the
lines that begin as the line typed so far), `Escape` back to the panel; while an input method composes (a conversion's candidates),
`Up`, `Down` and `Escape` are its own. `tzp` says the commands, `tzp verbs` what the bus takes, `skin read all` puts every panel in the
window, folded but a few.

## The bus

`tzp` starts it by itself, and it goes on when the window closes: a run book goes on too, up to its first row for a terminal, which waits
for the next run. `tzp bus status|stop|start`; its log is `~/.local/state/tezcatlipoca/bus.log`. It keeps the environment it was
started with: after changing `TEZCATL_HOME` or the like, `tzp bus stop`. A window started from a newer package replaces an older bus that nobody uses.

The window is one of its clients, which takes on the verbs only a window can do (`provide`), so it can be written in any language:
`bus/lib/tzp_bus.ex` says the messages.

**A WebSocket**, for what cannot open a Unix socket (a page, a program of another kind): `"ws_port": 8765` in
`~/.config/tezcatlipoca/config.json`, then `tzp bus stop`. It listens on 127.0.0.1 only, and takes only the token the bus writes
beside its socket, for you alone (`$XDG_RUNTIME_DIR/tezcatlipoca/ws.token`, a new one each time the bus starts):
`ws://127.0.0.1:8765/?token=...`. A frame is a message of the socket's, `{"id", "verb", "args"}` → `{"id", "ok", "result"|"error"}`;
after `subscribe`, `{"topic", "data"}`. `tzp bus status` says its port.

## Tools: programs that compute, for the bus

A tool is a program, of any language, whose verbs become the bus's: asked with a line, `tzp`, the socket or the WebSocket, and said
by `tzp verbs`. It only computes: a request in, an answer out, nothing drawn; where the answer goes is up to who asked. Each is a
file in `~/.config/tezcatlipoca/tools/` (read at each verb: no restart):

```json
{ "tool": "cell", "doc": "the cells of a grid", "mode": "resident", "cmd": ["~/bin/cell"],
  "verbs": [ { "id": "cell.of", "doc": "x, y, w, h: the cell the point is in",
               "params": [ {"name": "x", "type": "number", "required": true}, ... ] } ] }
```

- `mode`: `resident`, started at its first verb and kept (ended after ten minutes unasked, started again if it ends): a request a
  line on its stdin, `{"id", "verb", "params"}`, its answer a line on its stdout, `{"id", "ok": true, "value"}` or
  `{"id", "ok": false, "error"}`. `oneshot`, run for each verb: `CMD --once VERB PARAMS-JSON`, the answer's JSON on stdout.
  `server`, a WebSocket the tool listens on (`"url": "ws://127.0.0.1:PORT/"`), the resident messages a frame each.
- `params`: what each word typed becomes (a line gives text): `number`, `integer`, `boolean`, `object`, `array`; `required`.
  What is not named goes as it is.
- `tzp tools`: the tools, their verbs, which run, and the files that could not be read. An answer waits 30 s at most.

```
$ tzp cell.of x=17 y=33 w=8 h=16
{ "col": 3, "row": 3 }
```

## The skin

Written as in tezcatl's frame, in the line, in a shell after `tzp`, or as a run book's row. Three levels: the lines along the main axis
(primary), the places in a line (secondary), and the parts of a place, along the main axis again (tertiary). A place is the line, the
order in it and the part, from 1, as words or as `1,2,2` (with `h`: the first column, its second row, that row's second column); part
`0` or none is a place not divided. What runs in a panel goes on when it moves, changes its size or is folded; a border can be dragged.

A folded panel is only its name, with what it is (its `doc`), in a bar; the others share the rest. A panel folded before it was
ever opened runs nothing until it is opened: by its number after `F12`, a click on its bar, `focus`, `skin unfold`, or a table spawned
into it.

| Line | |
|---|---|
| `skin primary 1,2` / `skin secondary 1,2 [line]` / `skin tertiary 1,2 [line order]` | the ratios of the lines / of the places in one / of the parts of one (`main`, `sub`, `tert` too) |
| `skin zoom [-m\|-s\|-t] [n]` / `skin unzoom` / `skin equal [-m\|-s\|-t]` | the panel here n times (10) the others / back / even |
| `skin fold [<panel>\|all]` / `skin unfold [<panel>\|all]` | folded to its name / opened (`all`: every one but the one here) |
| `skin axis h\|v` | lines as columns or as rows |
| `skin add [line [order [part]]] <panel>` / `skin add line [n]` | a panel of `layouts/config.json` (`shell`, `claude`, `picture` ...; `add 1,2,2 shell` divides the place 1,2) / an empty line |
| `skin del <panel>\|<place>` / `skin del line [n]` | close it; refused while something runs in it (`halt <panel>` first, or `skin!` closes it all the same) |
| `halt <panel>` | what runs in a terminal ends (SIGHUP), the panel stays (`(ended)`); `skin del` closes it then |
| `skin hide [<panel>\|<place>]` / `skin show <panel> [<place>]` | out of the window, no bar left, what runs in it going on / back (no place: at the end of the line here; `focus` shows it too). Kept by `skin save` (`"hidden"`) |
| `skin move <panel> <place>` | moved there (`2,1`, `1,2,2`; where it is afterwards); what runs in it goes on, folded or not and its colours with it |
| `skin switch ver a b [line]` / `skin switch hor a b` / `skin switch ter a b [line order]` | swap places / lines / parts |
| `skin focus <panel>` / `x` / `x -` / `y` / `y -` | go there |
| `skin save [name]` / `skin read <name>` / `skin list` | kept in `~/.local/state/tezcatlipoca/skins/` |
| `skin color [<panel>\|<place>] frame\|bar\|text\|back\|glow <colour>\|none` | a panel's own colour (the one here without a panel): its frame, its name bar, a terminal's letters, its background, the glow around the letters; `#ff8800`, `#f80`, `orange`, `rgba(...)`; `none` takes it away. What runs in it goes on; `skin save` keeps it |
| `skin under [<panel>\|<place>] <picture>\|none` | a picture under a terminal's letters (a whole path: `/...`, `~/...`): a grid of `tzp grid make` laid cell by cell from the corner of the first letter, any other picture once, in that corner; the background colour under it. What runs goes on; `skin save` keeps it; a picture deleted is none |
| `skin window 1400x900\|max\|full\|normal` / `skin dock on\|off` | the window itself / the dock |
| `table tzp:panels` (panel `panels`) | every panel there is and can be: what it is, its place, folded or not, whether it runs. `Enter` goes there (adds it if it is not there), `Alt+f` folds, `Alt+h` hides and shows, `Alt+s` halts what runs (after a yes), `Alt+a` adds at a place, `Alt+d` closes, a place edited (`e` on it) moves it there (`skin move`; one not there is added there): each a line of the bus, said in the status line |
| `table tzp:verbs` (panel `dictionary`) | what the bus and the window take now, skin's words and tezcatl's intents, with what each does: `Enter` puts it into the input line |

Your settings (`lead`, `line`: `always` or `lead`, `font`, `glow`: a colour around white letters, such as `"#22b8ff"`, also in one panel of `panels`, `splash`: the picture of the start or `""`, `splash_seconds`, `panels`) go in `~/.config/tezcatlipoca/config.json`, over `layouts/config.json`.

Colours, from the narrowest: a panel's own in the skin (`skin color`), then its kind's in `panels` (`"frame"`, `"bar"`, `"text"`, `"back"`, `"glow"`, as `{"shell": {"frame": "#ff8800"}}`), then the window's. The window's look as a whole is yours in `~/.config/tezcatlipoca/style.css`, GTK's CSS read over the window's own: `.panel` (`.here`: the one here, `.folded`), `.name` (the name bar), `.said`, `.line`, `.bottom`, `vte-terminal`. A panel's own colours are over style.css.

## A grid under the letters

A terminal is a grid already, one letter a cell: a picture of its cells under the letters makes it a canvas of them, on which
an editor moves cell by cell (hjkl, a rectangle of `v`) and whose cells a tool counts.

```sh
tzp grid make ~/grids/g.svg -k        # this terminal's letter's cell (tzp panels says it: "cell"), kept in the kill ring
tzp grid make 9 18 ~/grids/g.svg      # or any two numbers: a cell's width and height in pixels
tzp skin under ~/grids/g.svg          # under this panel's letters (skin under <panel> ...: another's)
tzp grid size ~/grids/g.svg           # its two numbers again, from the file: {"w": 9, "h": 18, ...}
tzp grid del ~/grids/g.svg            # gone (only a grid: anything else is left); skin under none
```

`--style dots|lines|both` (a dot in the middle of each cell, lines along its top and left), `--colour #rrggbb[aa]`. A grid is an
SVG of one cell, its two numbers written in it (`data-tzp-grid="9 18"`): a tool given the path has the cell's size, and turns a
point of an SVG into a column and a row (from 1, as an editor counts). The panel's own font sets its cell: a grid made with
`tzp grid make PATH` in it fits.

**A canvas**: `tzp grid canvas FILE [-k]` lays out FILE in an editor (`nvim +Grid`; `--editor CMD`), a grid of that panel's own
cell under it (made once a size, in `~/.cache/tezcatlipoca/grids/`; `--grid G`: yours), and beside it the table of its objects,
`tzp table grid:FILE.objects.jsonl`. An object is a rectangle of cells: in the editor, select it (`v`, `V`, `Ctrl-v`) and Enter
(the Neovim below), or by hand:

```sh
printf 'a b\nc' | tzp group objects=FILE.objects.jsonl col=3 row=2 cols=4 rows=2 name=box    # {"path": ..., "id": "o1"}
tzp ungroup FILE.objects.jsonl o1
```

The bus appends it to the file, a JSON line each (`id`, `name`, `col`, `row`, `cols`, `rows`, the letters inside as `text`, the
`canvas` and the `panel` it was grouped in), and says it on the topic `grid/objects`; the table reads again by itself. In the
table, Enter: the editor there, its cursor on the object's first cell; `Alt+d`: the object taken away.

<details><summary>Neovim, for the grid: a mode without wrapping, columns at the left, or a background, and Enter on a selection: an object (a reference, for your own init.lua)</summary>

```lua
-- grid mode ----------------------------------------------------------------
-- A canvas of cells, one letter a cell, over a grid image the terminal shows beneath (tezcatlipoca's "under"): no wrapping,
-- no columns at the left (column 1 is the panel's first cell), the cursor free past the ends of lines, the background
-- see-through. :Grid toggles it in the window; nvim +Grid FILE, or NVIM_GRID=1 nvim FILE, starts in it.
local grid_saved = nil
local grid_opts = {
  wrap = false, number = false, relativenumber = false, signcolumn = "no", foldcolumn = "0", list = false,
  cursorline = true, cursorcolumn = true, colorcolumn = "", spell = false,
}
-- a rectangle of cells as an object (tezcatlipoca's tzp group, to FILE.objects.jsonl beside the file): v, V or Ctrl-v over
-- the cells, then Enter; a name asked (empty: its id). The letters of the rectangle go with it, spaces where there are none.
local function grid_letters(line, c1, c2)
  local cells, col = {}, 1
  for _, ch in ipairs(vim.fn.split(line, "\\zs")) do
    local w = math.max(1, vim.fn.strdisplaywidth(ch, col - 1))
    cells[col] = { ch = ch, w = w }
    col = col + w
  end
  local out, c = {}, c1
  while c <= c2 do
    local at = cells[c]
    if at and c + at.w - 1 <= c2 then
      table.insert(out, at.ch)
      c = c + at.w
    else
      table.insert(out, " ") -- nothing there, or half of a wide letter
      c = c + 1
    end
  end
  return (table.concat(out):gsub("%s+$", ""))
end
local function grid_group()
  local file = vim.fn.expand("%:p")
  if file == "" then return vim.notify("grid: the buffer has no file (its objects go beside it)", vim.log.levels.WARN) end
  local mode = vim.fn.mode()
  local a, b = vim.fn.getpos("v"), vim.fn.getpos(".")
  local va, vb = vim.fn.virtcol({ a[2], a[3], a[4] }, 1), vim.fn.virtcol({ b[2], b[3], b[4] }, 1)
  local r1, r2 = math.min(a[2], b[2]), math.max(a[2], b[2])
  local c1, c2 = math.min(va[1], vb[1]), math.max(va[2], vb[2])
  local lines = vim.api.nvim_buf_get_lines(0, r1 - 1, r2, false)
  if mode == "V" then
    c1, c2 = 1, 1
    for _, l in ipairs(lines) do c2 = math.max(c2, vim.fn.strdisplaywidth(l)) end
  end
  vim.api.nvim_feedkeys(vim.api.nvim_replace_termcodes("<Esc>", true, false, true), "nx", false)
  local text = {}
  for _, l in ipairs(lines) do table.insert(text, grid_letters(l, c1, c2)) end
  local name = vim.fn.input(("object %d,%d %dx%d, its name: "):format(c1, r1, c2 - c1 + 1, r2 - r1 + 1))
  local cmd = { "tzp", "group", "objects=" .. file .. ".objects.jsonl", "canvas=" .. file, "col=" .. c1, "row=" .. r1,
                "cols=" .. (c2 - c1 + 1), "rows=" .. (r2 - r1 + 1), "name=" .. name }
  vim.system(cmd, { stdin = table.concat(text, "\n"), text = true }, function(r)
    vim.schedule(function()
      if r.code == 0 then
        local ok, got = pcall(vim.json.decode, r.stdout)
        vim.notify("grid: " .. (ok and got.id or "grouped") .. " " .. name)
      else
        vim.notify("grid: " .. vim.trim(r.stderr ~= "" and r.stderr or r.stdout), vim.log.levels.ERROR)
      end
    end)
  end)
end
local function grid_on()
  if grid_saved then return end
  grid_saved = { win = {}, global = {} }
  for k, v in pairs(grid_opts) do
    grid_saved.win[k] = vim.wo[k]
    vim.wo[k] = v
  end
  for k, v in pairs({ virtualedit = "all", scrolloff = 0, sidescrolloff = 0, sidescroll = 1, laststatus = 0, ruler = true }) do
    grid_saved.global[k] = vim.o[k]
    vim.o[k] = v
  end
  grid_saved.eob = vim.opt.fillchars:get().eob
  vim.opt.fillchars:append({ eob = " " })
  for _, g in ipairs({ "Normal", "NormalNC", "EndOfBuffer", "SignColumn" }) do
    vim.api.nvim_set_hl(0, g, vim.tbl_extend("force", vim.api.nvim_get_hl(0, { name = g }), { bg = "NONE", ctermbg = "NONE" }))
  end
  if vim.fn.executable("tzp") == 1 then
    vim.keymap.set("x", "<CR>", grid_group, { desc = "grid: the rectangle as an object" })
  end
  vim.notify("grid: on (the cursor at " .. vim.fn.col(".") .. "," .. vim.fn.line(".") .. ")")
end
local function grid_off()
  if not grid_saved then return end
  for k, v in pairs(grid_saved.win) do vim.wo[k] = v end
  for k, v in pairs(grid_saved.global) do vim.o[k] = v end
  vim.opt.fillchars:append({ eob = grid_saved.eob or "~" })
  pcall(vim.keymap.del, "x", "<CR>")
  grid_saved = nil
  vim.cmd.colorscheme(vim.g.colors_name or "default") -- the backgrounds as they were
  vim.notify("grid: off")
end
vim.api.nvim_create_user_command("Grid", function(a)
  if a.args == "on" or (a.args == "" and not grid_saved) then grid_on() else grid_off() end
end, { nargs = "?", complete = function() return { "on", "off" } end, desc = "Grid mode: a canvas of cells" })
if vim.env.NVIM_GRID == "1" then
  vim.api.nvim_create_autocmd("VimEnter", { once = true, callback = grid_on })
end
```

</details>

## A witness work

`tzp work WORK [PLACE]` puts a witness work (witness's `docs/work.md`) into the window, on a line of its own: `flow-<work>`, its steps
(`table witness:WORK`), and a panel `w-<work>-<target>` a target (so works lie side by side), showing its terminal (`witness pane`), folded but the one of the first step
not done. In `flow`, `Enter` opens the row's target and folds the work's others; `Alt+d` done, `Alt+x` stopped, `Alt+w` doing, `Alt+o` todo
are written by `witness flow` (the file, the event), and the row moves to the step it leads to, its target opened. A work is shown so or by
`witness tui`, not both (witness refuses the other).

`tzp witness WORK [PLACE]` puts `witness tui WORK` into a panel of its own, `witness-<work>`: one panel a work, as many works as you
like (the `witness` panel of `skin add` is `witness tui` without a work, witness's one session of all works).

## Your own programs

Any program that runs in a terminal can be a panel.

- **Once**: `tzp launch [--at PLACE] [--id ID] CMD ...` in a shell (in the window or not) runs it in a new panel, named after it
  (`gophertube`, `gophertube2` ...), in that shell's directory; `--at`: a place (`2`, `1,2,2`), else a line of its own. When it
  ends the panel says `(ended)`: `skin del` closes it.
- **For good**: a kind of panel in `~/.config/tezcatlipoca/config.json`'s `panels`, over the ones shipped, key by key:

  ```json
  { "panels": {
      "youtube": { "doc": "GopherTube: search and watch", "cmd": ["gophertube"] },
      "notes":   { "doc": "my notes", "cmd": ["sh", "-c", "cd ~/notes && exec $EDITOR ."], "once": true, "frame": "#ff8800" } } }
  ```

  `cmd`: the program and its words (none: your shell; `[]`: an empty terminal for `spawn`); `cwd`; `doc`: said on its name when
  folded and in `tzp:panels`; `once`: only one of it; `fold`; the colours (`frame`, `bar`, `text`, `back`, `glow`). Then (after the
  window is opened again) `skin add youtube`, or `Enter` on its row in `tzp:panels`, or `skin read all` with it in your skin.
  `skin save` keeps where it is.
- A program the window gives a panel gets the window's environment (your shell's, with `TZP_SOCKET` and `TZP_PANEL`), so it can
  use `tzp` itself: `tzp send`, `tzp table`, `tzp launch` ...

## Xipe Totec

`xipe start` runs apart from the window, and is asked directly (`ws://127.0.0.1:<port>/`: `TZP_XIPE_URL`, else the session
running, else `XIPE_TOTEC_PORT`, else 4200); tezcatl's relay is not needed for it. `skin read xipe` is a window of its tables, the
editor and its dialogue; `skin add functions` (`rows`, `classes`, `xipe`) puts one into the skin you have.

| Line | |
|---|---|
| `xipe <line>` | the line as it is, its quotes too: typed in the panel `xipe` if there is one, else its answer is said. `tzp xipe` alone is the dialogue |
| `table xipe:functions` | `Alt+n` a new calc row, `Alt+r` its rows, `Alt+c` classify |
| `table xipe:rows` | `Alt+e` evaluate, `Alt+i` change the arguments and evaluate, `Alt+x` remove |
| `table xipe:classes` | what waits for a person, with the agent's reason: `Alt+a` approves the row, or the rows selected, all or none, after a yes |
| `table xipe:<method> [name=value]` | the answer of a method that only reads |

`Enter` opens the definition, `Ctrl+R` asks again (a table does not follow changes by itself), `Alt+?` says the keys. If a class, its
reason or its place is no longer what the table shows, the approval is refused: ask again and read it.

## Small tools, for any editor

What tezcatl's `code_editor` does beyond an editor is not put into the window: it is a program of its own, which needs neither
the window nor Nix, and how an editor calls it is yours to write.

`tools/juncture` (one file, Python's standard library) keeps points of a file's whole text as a tree: `juncture point FILE [-m NOTE]`,
`back`, `forward`, `go FILE j3`, `tree`, `cat`, `diff`, `list`, `forget`. Moving keeps the edits made since as a point first. Unlike
tezcatl's, the points stay after a restart (`~/.local/state/juncture`), as plain text only you can read. `juncture -h` says the rest.

`tools/killring` (one file too) keeps the texts you copied: `killring add [--at N] [TEXT]` (or stdin; `--at`: the Nth place, not the
front), `get [N]`, `list`, `rm N`, `clear`, and `pick [--cut N]`, a list to choose from in a terminal (`--cut` or `KILLRING_CUT`: a text
cut at N letters, with `…`; `f` shows the one chosen whole). They are plain text only you can read (`~/.local/state/killring`), 100 at most: remove a
password copied. The window itself keeps none, it only passes them on:

| In the window | |
|---|---|
| `F12` `y` | the text selected in the terminal here goes to the kill ring and to the desktop's clipboard (`Shift` with the mouse selects in a program that takes the mouse) |
| `F12` `p` / `F12` `v` | the newest of the kill ring / the desktop's clipboard, pasted here |
| `skin add killring` | the list as a panel: `Enter` pastes into the terminal you came from, `P` also removes it, `D` removes it, `f` shows it whole over the window (`float`) |
| `tzp float [TITLE] < TEXT` | any text whole over the window, a little larger (`.float-text` in style.css); `Esc`, `q` or `f` closes it, `j` `k` `space` `b` `g` `G` scroll |
| `tzp selection [PANEL]`, `tzp paste [PANEL]` | the same two for your own scripts: the text on stdout, from stdin |

Another program in its place: `"copy"` and `"paste"` in your settings, such as `["xclip", "-sel", "c"]`. In Kakoune, `<a-|>killring add<ret>` and
`!killring get<ret>`; in VisiData, `options.clipboard_copy_cmd = "killring add"`.

### -k: a path kept behind what you copied

A command that leads somewhere takes `-k`: when it succeeds, the path it names (a file, else a directory; absolute) goes into the
kill ring **second**, behind the text copied last, so that what you copied stays first and the path is a `get 2` away. Kept one after
another, the paths go third, fourth ... (the bus counts them); a copy in between starts again at the second.

| | the path kept |
|---|---|
| `tzp launch -k ...` | the directory it was launched in |
| `tzp work -k WORK`, `tzp witness -k WORK` | the work's file |
| `tzp shot -k PATH`, `skin save -k [NAME]` | the picture, the skin's file (any line: the path its answer names) |
| `tzp keep PATH` | PATH itself |

The rule for what is added later: a command that makes, opens or names a file or a directory takes `-k`, which nothing else may mean;
it keeps only on success, and only in the kill ring (not the desktop's clipboard).

For Kakoune there is also `tools/juncture.kak`, loaded by nothing: source it from your `kakrc` if you want it. `:juncture point`, `back`,
`forward`, `go j3` then work on the unsaved text, and `u` undoes them.

| Part | File |
|---|---|
| the bus: JSON lines on a Unix socket only you can open (`$XDG_RUNTIME_DIR/tezcatlipoca/bus.sock`); who hears what, and who took on which verbs | `bus/lib/tzp_bus.ex`, `client.ex`, `hub.ex`, `verbs.ex`; its other end: `tzp/bus.py` |
| a line: `send shell "make"`, `open lib/a.ex:12`, `table magit.branches`, `run book.json` | `bus/lib/lines.ex` |
| tezcatl's intents, read from its files (`TEZCATL_HOME`, else `~/my_app/tezcatl`), run with `emacsclient --eval` | `bus/lib/intents.ex`, `emacs/init.el` |
| an intent's table in VisiData: the declared keys are `Alt+<key>`, `Enter` opens the row's file | `visidata/tzp_vd.py` |
| run_table: tezcatl's books and templates; `input` is a terminal panel, or `t` for a line of the bus | `bus/lib/book.ex`, `runner.ex` |
| `activity.json` version 1, and 2 (`match`, `set`, `group`, `fly`) | `window/src/activity.rs`, `picture.rs`, `svg.rs` |
| the skin: sizes, places, its lines | `window/src/skin/` (the value, `command.rs` its lines, `border.rs` the mouse), `board.rs` |
| Xipe Totec: a line from the bus; its dialogue and rows; its tables | `bus/lib/xipe.ex`; `tzp/xipe.py`, `tzp/xipe_sheets.py` |
| the window: its keys and verbs, its terminals, its end of the bus | `window/src/window/` (`bus.rs` its verbs, `skins.rs`, `panels.rs`, `keys.rs`, `said.rs`), `term.rs`, `link.rs`, `layouts/` |
| the commands of `tzp`; it starts the bus, then the window in its own place | `tzp/__main__.py` |

**Whoever can open the socket can type into your terminals**: it is for programs run as you, as your shell is.

Not there: task_table, markdown, Xipe Totec's graph as a picture, `insert-if` in a book, intents of the kind
`keys`. Git asking for a password fails, since nobody sees that Emacs (use an ssh agent).

Tests: `cargo test` in `window`, `python3 test/test_core.py`, `test/test_juncture.py`, `test/test_killring.py`, `elixir bus/test/bus_test.exs`; `nix run .#e2e` (a virtual display, an Emacs, a repository and, if `xipe` is on PATH, a Xipe Totec of its own; `app/test/e2e.sh` in `nix develop` for the files here).
