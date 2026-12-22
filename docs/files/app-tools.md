# app/tools/

`juncture` (points of a file's whole text kept as a tree: `point`, `back`, `forward`, `go`, `tree`, `diff` …),
`juncture.kak` (Kakoune's commands for it, loaded by nothing: source it from a `kakrc`), and `killring` (the texts copied,
the newest first: `add [--at N]`, `get`, `list`, `rm`, `clear`, `pick [--cut N]`). Installed on PATH by the package; `app/bin/`
links to them. Their state: `~/.local/state/juncture`, `~/.local/state/killring`, plain text only the owner can read.

## D-small-tools

What tezcatl's `code_editor` did beyond an editor is not put into the window: each is one file of Python's standard library,
needing neither the window nor Nix, and how an editor calls it is the person's to write. Why: any editor (or none) can use
them, they outlive any one window, and the window stays a window. The killring keeps 100 texts at most; a password copied
is to be removed by the person (`rm`).
