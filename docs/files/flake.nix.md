# flake.nix

The package (`tzp` on PATH, the window, the bus compiled), the window's crates as a derivation of their own, the dev shell,
the checks and the e2e runner. Linux x86_64; the same nixpkgs as tezcatl's.

The wrapper `bin/tzp` names everything the package brings (`TZP_WINDOW`, `TZP_ELIXIR`, `TZP_PYTHON`, `TZP_ERL_LIBS`,
`TZP_EMACS_BIN`, `TZP_PATH`) instead of putting it on the person's PATH; Kakoune and VisiData come last on PATH so the
person's own win.

## D-window-alone

Since 0.3.0 this repository is the GTK window alone, installed and developed with Nix. Up to v0.2.2 it packaged tezcatl (the
window in a browser page) in Poca as one tarball for Linux without Nix (`build.sh`, `bundle/`, `container/`,
`versions.lock`); that packaging is gone and the tarballs stay in the Releases. Why: the window no longer needs a browser,
and one way of installing is kept working rather than two.

## D-env-before

A program in a panel gets the environment the person had before the Nix wrapper, not the one `wrapGAppsHook4` made for GTK.
The wrapper saves it first (`TZP_ENV_BEFORE`: `env -0 | base64`), and the window restores it for each child
(`child_env` in `app/window/src/window/mod.rs`), adding only the package's own `TZP_*` and `bin/` in front of PATH. Why: a
terminal that inherits GTK's `XDG_DATA_DIRS`, `GIO_*` and the like behaves differently from the person's own shell.

## D-crane

The window's crates (gtk4, vte4, librsvg …) are built once by crane (`buildDepsOnly`, from `Cargo.toml` and `Cargo.lock`
only) and kept; a change of the window compiles the window only. The tests are `checks.default` and `checks.window`
(`nix flake check`), not part of each install. Why: `nix profile upgrade` took about 100 s after a change of Rust and 20 s
after one of Python or Elixir; now about 15 s either way.
