{
  description = "tezcatlipoca: terminals (VTE) and pictures (SVG) in one window, joined by a general bus (app/)";

  # The same nixpkgs as tezcatl's. The tarball (build.sh) does not use this flake: it is built outside Nix.
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/6201e203d09599479a3b3450ed24fa81537ebc4e";

  outputs = { self, nixpkgs }:
    let
      system = "x86_64-linux";
      pkgs = import nixpkgs { inherit system; };
      lib = pkgs.lib;
      python = pkgs.python3.withPackages (p: [ p.pygobject3 p.pycairo ]);
      # runs tezcatl's intents, without a window (app/emacs/init.el)
      emacs = (pkgs.emacsPackagesFor pkgs.emacs).emacsWithPackages (e: [ e.magit ]);
      tools = lib.makeBinPath [ pkgs.kakoune pkgs.visidata ];
      inputMethod = "${pkgs.fcitx5-gtk}/lib/gtk-4.0";

      tezcatlipoca = pkgs.stdenv.mkDerivation {
        pname = "tezcatlipoca";
        version = lib.trim (builtins.readFile ./VERSION);
        src = ./app;
        nativeBuildInputs = [ pkgs.gobject-introspection pkgs.wrapGAppsHook4 pkgs.makeShellWrapper ];
        buildInputs = [ pkgs.gtk4 pkgs.vte-gtk4 pkgs.librsvg python ];
        dontBuild = true;
        dontWrapGApps = true;
        postPatch = "patchShebangs tools";      # the tests run it as it is run
        doCheck = true;
        nativeCheckInputs = [ pkgs.kakoune ];
        checkPhase = "python3 test/test_core.py && python3 test/test_juncture.py && python3 test/test_killring.py";
        installPhase = ''
          mkdir -p $out/share/tezcatlipoca $out/bin
          cp -r bin emacs layouts scenes tools tzp visidata $out/share/tezcatlipoca/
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
            --set TZP_BIN $out/bin --set TZP_PYTHON ${python}/bin/python3 \
            --set-default TZP_EMACS_BIN ${emacs}/bin
        '';
        meta.mainProgram = "tzp";
      };

      e2e = pkgs.writeShellApplication {
        name = "tezcatlipoca-e2e";
        runtimeInputs = [ tezcatlipoca pkgs.kakoune pkgs.xorg-server pkgs.xdotool pkgs.git pkgs.python3 pkgs.procps ];
        text = "TZP_BIN=${tezcatlipoca}/bin exec bash ${./app/test/e2e.sh}";
      };
    in
    {
      packages.${system} = { default = tezcatlipoca; inherit e2e; };
      checks.${system}.default = tezcatlipoca;

      # app/bin/tzp from the files here
      devShells.${system}.default = pkgs.mkShell {
        nativeBuildInputs = [ pkgs.gobject-introspection pkgs.wrapGAppsHook4 ];
        buildInputs = [ pkgs.gtk4 pkgs.vte-gtk4 pkgs.librsvg python ];
        packages = [ pkgs.kakoune pkgs.visidata pkgs.xorg-server pkgs.xdotool ];
        shellHook = ''
          export GTK_PATH="${inputMethod}''${GTK_PATH:+:$GTK_PATH}" TZP_EMACS_BIN="''${TZP_EMACS_BIN:-${emacs}/bin}"
        '';
      };
    };
}
