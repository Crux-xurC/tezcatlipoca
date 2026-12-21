{
  description = "tezcatlipoca: terminals (VTE) and pictures (SVG) in one window, joined by a general bus (app/)";

  # The same nixpkgs as tezcatl's
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/6201e203d09599479a3b3450ed24fa81537ebc4e";
  # the window's crates built once (cargoArtifacts) and kept: a change of the window compiles the window only
  inputs.crane.url = "github:ipetkov/crane";

  outputs = { self, nixpkgs, crane }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs { inherit system; };
      lib = pkgs.lib;
      python = pkgs.python3;
      # runs tezcatl's intents, without a window (app/emacs/init.el)
      emacs = (pkgs.emacsPackagesFor pkgs.emacs).emacsWithPackages (e: [ e.magit ]);
      # the bus (app/bus): the Elixir tezcatl, Xipe Totec and Citlalpol run on; named, not put on a panel's PATH
      elixir = pkgs.beam.packages.erlang_27.elixir;
      # the bus's WebSocket: cowboy (its server), gun (to the tools that are servers)
      hex = import ./nix/relay-packages.nix { inherit pkgs; beamPackages = pkgs.beam.packages.erlang_27; };
      erlLibs = lib.concatMapStringsSep ":" (d: "${d}/lib/erlang/lib") [ hex.cowlib hex.ranch hex.cowboy hex.gun ];
      tools = lib.makeBinPath [ pkgs.kakoune pkgs.visidata ];
      # what the window (app/window, Rust) links to; librsvg itself is a crate of it
      windowLibs = [ pkgs.gtk4 pkgs.vte-gtk4 pkgs.cairo pkgs.pango pkgs.libxml2 pkgs.freetype pkgs.harfbuzz pkgs.librsvg ];
      inputMethod = "${pkgs.fcitx5-gtk}/lib/gtk-4.0";

      craneLib = crane.mkLib pkgs;
      cargoVendorDir = craneLib.vendorCargoDeps { cargoLock = ./app/window/Cargo.lock; };
      windowArgs = {
        pname = "tzp-window";
        version = lib.trim (builtins.readFile ./VERSION);
        strictDeps = true;
        nativeBuildInputs = [ pkgs.pkg-config ];
        buildInputs = windowLibs;
        inherit cargoVendorDir;
      };
      # the crates the window uses, compiled: made again only when Cargo.toml or Cargo.lock change
      windowDeps = craneLib.buildDepsOnly (windowArgs // {
        src = lib.fileset.toSource { root = ./app/window; fileset = lib.fileset.unions [ ./app/window/Cargo.toml ./app/window/Cargo.lock ]; };
      });
      window = craneLib.buildPackage (windowArgs // {
        # layouts and scenes: its tests read them
        src = lib.fileset.toSource { root = ./app; fileset = lib.fileset.unions [ ./app/window ./app/layouts ./app/scenes ]; };
        sourceRoot = "source/window";
        cargoToml = ./app/window/Cargo.toml;
        cargoLock = ./app/window/Cargo.lock;
        cargoArtifacts = windowDeps;
        doCheck = false;        # its tests: checks.window (nix flake check), not each install
      });

      tezcatlipoca = pkgs.stdenv.mkDerivation {
        pname = "tezcatlipoca";
        version = lib.trim (builtins.readFile ./VERSION);
        src = ./app;
        nativeBuildInputs = [ pkgs.wrapGAppsHook4 pkgs.makeShellWrapper ];
        buildInputs = [ pkgs.gtk4 pkgs.librsvg python ];
        # compiled here, so that the bus starts at once
        buildPhase = "mkdir -p bus/ebin && ERL_LIBS=${erlLibs} ELIXIR_ERL_OPTIONS=+fnu HOME=$TMPDIR ${elixir}/bin/elixirc -o bus/ebin bus/lib/*.ex";
        dontWrapGApps = true;
        postPatch = "patchShebangs tools";      # the tests run it as it is run
        doCheck = false;        # the tests: checks.default (nix flake check), not each install
        nativeCheckInputs = [ pkgs.kakoune elixir ];
        checkPhase = "python3 test/test_core.py && python3 test/test_juncture.py && python3 test/test_killring.py && ERL_LIBS=${erlLibs} ELIXIR_ERL_OPTIONS=+fnu elixir bus/test/bus_test.exs";
        installPhase = ''
          mkdir -p $out/share/tezcatlipoca $out/bin
          cp -r bin bus emacs layouts scenes tools tzp visidata $out/share/tezcatlipoca/
          ln -s $out/share/tezcatlipoca/tools/{juncture,killring} $out/bin/
        '';
        # The person's environment is kept first (TZP_ENV_BEFORE): a panel's program gets that one, not GTK's of here.
        # Kakoune and VisiData come last on PATH, so the person's own are used when there are any.
        preFixup = ''
          makeShellWrapper $out/share/tezcatlipoca/bin/tzp $out/bin/tzp \
            --run 'export TZP_ENV_BEFORE="''${TZP_ENV_BEFORE:-$(${pkgs.coreutils}/bin/env -0 | ${pkgs.coreutils}/bin/base64 -w0)}"' \
            "''${gappsWrapperArgs[@]}" \
            --prefix GTK_PATH : ${inputMethod} \
            --suffix PATH : ${tools} --set TZP_PATH ${tools} \
            --set TZP_ERL_LIBS ${erlLibs} \
            --set TZP_BIN $out/bin --set TZP_PYTHON ${python}/bin/python3 --set TZP_ELIXIR ${elixir}/bin/elixir \
            --set TZP_WINDOW ${window}/bin/tzp-window \
            --set-default TZP_EMACS_BIN ${emacs}/bin
        '';
        meta.mainProgram = "tzp";
      };

      e2e = pkgs.writeShellApplication {
        name = "tezcatlipoca-e2e";
        runtimeInputs = [ tezcatlipoca pkgs.kakoune pkgs.xorg-server pkgs.xdotool pkgs.git pkgs.python3 pkgs.procps pkgs.imagemagick ];
        text = "TZP_BIN=${tezcatlipoca}/bin exec bash ${./app/test/e2e.sh}";
      };
    in
    {
      packages.${system} = { default = tezcatlipoca; inherit e2e; };
      checks.${system} = {
        default = tezcatlipoca.overrideAttrs { doCheck = true; };
        window = window.overrideAttrs { doCheck = true; };
      };

      # app/bin/tzp from the files here (the window: cargo build --release in app/window)
      devShells.${system}.default = pkgs.mkShell {
        nativeBuildInputs = [ pkgs.wrapGAppsHook4 pkgs.pkg-config ];
        buildInputs = windowLibs ++ [ python ];
        packages = [ pkgs.cargo pkgs.rustc pkgs.clippy elixir pkgs.kakoune pkgs.visidata pkgs.xorg-server pkgs.xdotool pkgs.imagemagick ];
        shellHook = ''
          export TZP_ERL_LIBS="${erlLibs}"
          export GTK_PATH="${inputMethod}''${GTK_PATH:+:$GTK_PATH}" TZP_EMACS_BIN="''${TZP_EMACS_BIN:-${emacs}/bin}"
        '';
      };
    };
}
