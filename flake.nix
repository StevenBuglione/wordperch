{
  description = "WordPerch: Rust toolchains, development shells and the server build";

  inputs = {
    # The workstation's own nixpkgs revision, so shells reuse what is already in the store.
    nixpkgs.url = "github:NixOS/nixpkgs/1c89083e451e891152365b799595cf7790a43325";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    crane.url = "github:ipetkov/crane";
    # Development builds only. Never used by the gate or for anything that ships.
    forge = {
      url = "github:0xtlt/forge/v0.2.2";
      inputs.nixpkgs.follows = "nixpkgs";
      inputs.rust-overlay.follows = "rust-overlay";
    };
  };

  outputs = { self, nixpkgs, rust-overlay, crane, forge }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      forAllSystems = f: nixpkgs.lib.genAttrs systems (system:
        f (import nixpkgs { inherit system; overlays = [ rust-overlay.overlays.default forge.overlays.default ]; }));

      # Matches rust-toolchain.toml and the rustc that forge's backend plugin links against.
      devToolchain = pkgs: pkgs.rust-bin.nightly."2026-11-13".minimal.override {
        extensions = [ "rustfmt" "clippy" "rust-src" "rust-analyzer" "rustc-codegen-cranelift-preview" ];
        targets = [ "wasm32-wasip2" ];
      };
      # Everything that is checked by the gate or shipped.
      shipToolchain = pkgs: pkgs.rust-bin.stable."1.100.1".minimal.override {
        extensions = [ "rustfmt" "clippy" ];
        targets = [ "wasm32-wasip2" ];
      };

      # pdfium (Apache-2.0, BSD-3-Clause and MIT) for the content helper's PDF jobs (#266). The helper binds it at run
      # time from WORDPERCH_PDFIUM_LIBRARY; the build bakes this store path in as its default, which also keeps it in
      # the server's closure.
      pdfiumLibrary = pkgs: "${pkgs.pdfium}/lib/libpdfium.so";

      # The IANA time-zone database the server reads region zones from (jiff, #270 D6): the package sets TZDIR to it so
      # a release never depends on the host's copy, and the shells use it so tests read the same release.
      zoneinfo = pkgs: "${pkgs.tzdata}/share/zoneinfo";

      commonTools = pkgs: with pkgs; [
        pkg-config
        clang
        cargo-nextest
        cargo-deny
        cargo-hakari
        sqlite
      ];

      # The agent runtime's static Go helpers (#154, #157, #175, #268): the egress proxy, the volume helper, Claude's
      # launcher, OpenCode's key relay and WordPerch's tools, for each Linux architecture an engine runs, as the
      # Gradle build makes them for the Kotlin server (services/server/build.gradle.kts). They have no dependencies
      # and nothing is downloaded. The server package carries them in libexec/wordperch/agent/<program>-linux-<arch>.
      agentHelpers = pkgs: pkgs.buildGoModule {
        pname = "wordperch-agent-helpers";
        version = pkgs.lib.trim (builtins.readFile ./gradle/wordperch-version.txt);
        src = pkgs.lib.fileset.toSource {
          root = ./tools/dev/opencode;
          fileset = pkgs.lib.fileset.unions (map (p: ./tools/dev/opencode + "/${p}")
            [ "go.mod" "egress" "prepare" "claudelaunch" "relay" "tools" ]);
        };
        vendorHash = null;
        env.CGO_ENABLED = "0";
        buildPhase = ''
          runHook preBuild
          for arch in amd64 arm64; do
            for program in egress prepare claudelaunch relay tools; do
              GOOS=linux GOARCH=$arch go build -trimpath -buildvcs=false -ldflags="-s -w -buildid=" \
                -o "$out/libexec/wordperch/agent/$program-linux-$arch" "./$program"
            done
          done
          runHook postBuild
        '';
        # Their tests run with the Go toolchain in tools/dev/opencode; the build only makes the programs.
        doCheck = false;
        installPhase = "runHook preInstall; runHook postInstall";
        meta.description = "WordPerch's agent runtime helpers";
      };

      # Plugins that `tools/plugin-kit/new` added to the guests' workspace: the members of plugins/Cargo.toml that no glob
      # or fixed entry in `pluginSources` already covers, such as `anki-export`.
      scaffoldedPlugins = lib: builtins.filter
        (member: !(lib.hasInfix "*" member) && !(builtins.elem member [ "open-library" "sdk/rust" "sdk/cli" ]))
        (builtins.fromTOML (builtins.readFile ./plugins/Cargo.toml)).workspace.members;
      # The guests' workspace as the Nix builds see it: sources, manifests and the lock, never a built package.
      pluginSources = lib: lib.fileset.difference
        (lib.fileset.unions ([
          ./plugins/Cargo.toml ./plugins/Cargo.lock ./plugins/wit ./plugins/sdk ./plugins/fixtures ./plugins/samples-rs
          # Only Open Library's Rust: the Kotlin module beside it is Gradle's.
          ./plugins/open-library/Cargo.toml ./plugins/open-library/plugin.json
          (lib.fileset.fileFilter (file: file.hasExt "rs") ./plugins/open-library/src)
        ] ++ map
          (member: lib.fileset.fileFilter
            (file: file.hasExt "rs" || builtins.elem file.name [ "Cargo.toml" "plugin.json" "pack-flags" ])
            (./plugins + "/${member}"))
          (scaffoldedPlugins lib)))
        (lib.fileset.unions [
          (lib.fileset.fileFilter (file: file.hasExt "wasm") ./plugins)
          (lib.fileset.maybeMissing ./plugins/fixtures/SHA256SUMS)
        ]);

      # The plugin guests (#269): the `wordperch-plugin` command, built natively, and every package under plugins, built
      # for wasm32-unknown-unknown with nixpkgs' rustc and packed by that command. `$out` mirrors plugins/: each test
      # fixture's `fixtures/<name>/<name>.wasm` (packed with --fixture), Open Library's `open-library/openlibrary.wasm`,
      # each sample's `samples-rs/<dir>/<plugin id>.wasm` and each scaffolded plugin's `<dir>/<plugin id>.wasm`, with
      # `fixtures/SHA256SUMS` over all of them, which `plugins/fixtures/build --check` compares with the committed copies.
      # Crates come from plugins/Cargo.lock; nothing else is downloaded.
      pluginFixtures = pkgs: pkgs.stdenv.mkDerivation {
        pname = "wordperch-plugin-fixtures";
        version = pkgs.lib.trim (builtins.readFile ./gradle/wordperch-version.txt);
        src = pkgs.lib.fileset.toSource { root = ./plugins; fileset = pluginSources pkgs.lib; };
        scaffolded = map (member: member + "/") (scaffoldedPlugins pkgs.lib);
        cargoDeps = pkgs.rustPlatform.importCargoLock { lockFile = ./plugins/Cargo.lock; };
        nativeBuildInputs = [ pkgs.rustPlatform.cargoSetupHook pkgs.rustc pkgs.cargo ];
        # nixpkgs builds rustc without its own copy of LLD, so Wasm links with the wasm-ld from the lld package.
        CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER = "${pkgs.lld}/bin/wasm-ld";
        buildPhase = ''
          runHook preBuild
          cargo build --offline --locked --release --package wordperch-plugin-cli
          # Each package: its directory, crate and output path. A fixture's crate and file are named for its directory;
          # anything else names its crate in Cargo.toml and its file for its plugin id.
          dirs=() crates=() files=()
          for dir in fixtures/*/ open-library/ samples-rs/*/ $scaffolded; do
            dir=''${dir%/}
            [[ -f $dir/plugin.json ]] || continue
            dirs+=("$dir")
            if [[ $dir == fixtures/* ]]; then
              crates+=("wordperch-fixture-''${dir#fixtures/}")
              files+=("$dir/''${dir#fixtures/}.wasm")
            else
              crates+=("$(sed -n 's/^name = "\(.*\)"$/\1/p' "$dir/Cargo.toml" | head -n 1)")
              id=$(grep -o '"id" *: *"[^"]*"' "$dir/plugin.json" | head -n 1 | sed 's/.*"\([^"]*\)"$/\1/')
              files+=("$dir/$id.wasm")
            fi
          done
          # Cargo unifies the features of the crates it builds together, so the fixtures are built as one set and every
          # other package alone: a shipped package's bytes don't change when another package's dependencies do.
          wasm() { cargo build --offline --locked --release --target wasm32-unknown-unknown "$@"; }
          wasm $(printf -- '--package %s ' $(printf '%s\n' "''${crates[@]}" | grep '^wordperch-fixture-'))
          for crate in "''${crates[@]}"; do
            [[ $crate == wordperch-fixture-* ]] || wasm --package "$crate"
          done
          for i in "''${!dirs[@]}"; do
            dir=''${dirs[i]}
            mkdir -p "$out/$dir"
            # A package the server must refuse lists `--unchecked` in its pack-flags file.
            flags=()
            [[ $dir == fixtures/* ]] && flags+=(--fixture)
            [[ -f $dir/pack-flags ]] && read -ra more <"$dir/pack-flags" && flags+=("''${more[@]}")
            target/release/wordperch-plugin pack "''${flags[@]}" \
              "target/wasm32-unknown-unknown/release/''${crates[i]//-/_}.wasm" "$dir/plugin.json" "$out/''${files[i]}"
          done
          (cd "$out/fixtures" && sha256sum -- */*.wasm ../open-library/*.wasm ../samples-rs/*/*.wasm \
            $(for dir in $scaffolded; do echo "../$dir*.wasm"; done) >SHA256SUMS)
          runHook postBuild
        '';
        installPhase = "runHook preInstall; runHook postInstall";
        doCheck = false; # The guests' tests run natively: plugins/fixtures/build --check and tools/dev/rust-gate.
        meta.description = "WordPerch's plugin test fixtures as packages";
      };

      # The plugin kit's templates, checked (#269): `tools/plugin-kit/new` scaffolds each kind into the guests' workspace
      # in the sandbox, under a short name and a 40-character one. The scaffolds pass rustfmt, clippy and their own tests,
      # build for wasm32-unknown-unknown with the fixtures' toolchain, pack, and pass `wordperch-plugin check`. `$out`
      # holds the packages. Offline: plugins/Cargo.lock's crates and plain nixpkgs only. Built by
      # tests/integration/test_plugin_kit.py.
      pluginKitTemplates = pkgs: pkgs.stdenv.mkDerivation {
        pname = "wordperch-plugin-kit-templates";
        version = pkgs.lib.trim (builtins.readFile ./gradle/wordperch-version.txt);
        src = pkgs.lib.fileset.toSource {
          root = ./.;
          fileset = pkgs.lib.fileset.unions [
            (pluginSources pkgs.lib) ./rustfmt.toml ./tools/plugin-kit/new ./tools/plugin-kit/templates
          ];
        };
        cargoRoot = "plugins";
        cargoDeps = pkgs.rustPlatform.importCargoLock { lockFile = ./plugins/Cargo.lock; };
        nativeBuildInputs = [
          pkgs.rustPlatform.cargoSetupHook pkgs.rustc pkgs.cargo pkgs.rustfmt pkgs.clippy pkgs.python3
        ];
        CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER = "${pkgs.lld}/bin/wasm-ld";
        buildPhase = ''
          runHook preBuild
          cd plugins
          cargo build --offline --locked --release --package wordperch-plugin-cli
          names=()
          for kind in library provider assistant; do
            for name in "kit-$kind" "''${kind:0:1}-abcdefghij-klmnopqrst-uvwxyzabcd-efghi"; do
              python3 ../tools/plugin-kit/new "$kind" "$name" --root ..
              names+=("$name")
            done
          done
          packages=$(printf -- '--package %s ' "''${names[@]}")
          # The new members join Cargo.lock here; they add no crate the lock doesn't already have.
          cargo fmt --check $packages
          cargo clippy --offline --all-targets $packages -- -D warnings
          cargo test --offline $packages
          mkdir -p "$out"
          for name in "''${names[@]}"; do
            cargo build --offline --release --target wasm32-unknown-unknown --package "$name"
            target/release/wordperch-plugin pack \
              "target/wasm32-unknown-unknown/release/''${name//-/_}.wasm" "$name/plugin.json" "$out/$name.wasm"
            target/release/wordperch-plugin check "$name" "$out/$name.wasm"
          done
          runHook postBuild
        '';
        installPhase = "runHook preInstall; runHook postInstall";
        doCheck = false; # The build is the check.
        meta.description = "WordPerch's plugin kit templates, scaffolded, built and checked";
      };

      server = pkgs:
        let
          craneLib = (crane.mkLib pkgs).overrideToolchain (_: shipToolchain pkgs);
          root = ./.;
          src = pkgs.lib.fileset.toSource {
            inherit root;
            fileset = pkgs.lib.fileset.unions [
              ./Cargo.toml
              ./Cargo.lock
              ./.cargo/config.toml
              ./crates
              ./xtask
              # wordperch-plugins generates its host bindings from the plugin API's WIT at build time.
              ./plugins/wit
              ./gradle/wordperch-version.txt
              (pkgs.lib.fileset.maybeMissing ./CHANGELOG.md)
              # wordperch-store embeds the Kotlin server's migrations, the one copy both servers run.
              ./services/server/src/main/resources/db/migration
            ];
          };
          common = {
            inherit src;
            pname = "wordperch-server";
            version = pkgs.lib.trim (builtins.readFile ./gradle/wordperch-version.txt);
            strictDeps = true;
            nativeBuildInputs = [ pkgs.pkg-config ];
            WORDPERCH_PDFIUM_LIBRARY = pdfiumLibrary pkgs;
          };
          cargoArtifacts = craneLib.buildDepsOnly common;
        in
        craneLib.buildPackage (common // {
          inherit cargoArtifacts;
          # The content helper ships beside `wordperch`, which starts it for each native book-format job.
          cargoExtraArgs = "--locked --package wordperch-server --package wordperch-content-helper";
          nativeBuildInputs = common.nativeBuildInputs ++ [ pkgs.makeBinaryWrapper ];
          doCheck = false; # The gate runs the tests with cargo-nextest in the ci shell.
          # The agent runtime's helpers beside the server, where it and a Preview build find them without Gradle.
          postInstall = ''
            mkdir -p $out/libexec/wordperch
            ln -s ${agentHelpers pkgs}/libexec/wordperch/agent $out/libexec/wordperch/agent
            wrapProgram $out/bin/wordperch --set TZDIR ${zoneinfo pkgs}
          '';
          meta.mainProgram = "wordperch";
        });

      # The server's container image (#270, M10 decision D10): the package above as the service user 10001 with its
      # state, assets and secrets folders, the CA bundle, the time zones and a small shell for operators' commands,
      # laid out as deploy/Dockerfile's image was. The web reader goes in /opt/wordperch/web from
      # `tools/dev/flutter-reader`, which Nix doesn't build. `kotlinChild` adds the JDK the Kotlin server needs as the
      # Rust server's child until slice S8 removes it; tests/integration/server_image.py adds that server and the
      # reader to it for the restore and container checks.
      image = pkgs: { kotlinChild ? false }: pkgs.dockerTools.buildLayeredImage {
        name = if kotlinChild then "wordperch-kotlin-child" else "wordperch";
        contents = [ (server pkgs) pkgs.busybox pkgs.cacert ]
          ++ pkgs.lib.optionals kotlinChild [ pkgs.jdk17_headless ];
        fakeRootCommands = ''
          mkdir -p etc tmp var/lib/wordperch/state var/lib/wordperch/assets var/lib/wordperch/secrets opt/wordperch
          echo 'root:x:0:0:root:/root:/bin/sh' > etc/passwd
          echo 'wordperch:x:10001:10001:WordPerch:/var/lib/wordperch:/bin/sh' >> etc/passwd
          printf 'root:x:0:\nwordperch:x:10001:\n' > etc/group
          chmod 1777 tmp
          chown 10001:10001 var/lib/wordperch/state var/lib/wordperch/assets var/lib/wordperch/secrets
          chmod 0700 var/lib/wordperch/state var/lib/wordperch/assets var/lib/wordperch/secrets
        '';
        enableFakechroot = false;
        config = {
          User = "10001:10001";
          Cmd = [ "wordperch" ];
          ExposedPorts."8785/tcp" = { };
          Env = [
            "PATH=/bin"
            "SSL_CERT_FILE=/etc/ssl/certs/ca-bundle.crt"
            "TZDIR=${pkgs.tzdata}/share/zoneinfo"
            "WORDPERCH_STATE_DIR=/var/lib/wordperch/state"
            "WORDPERCH_ASSETS_DIR=/var/lib/wordperch/assets"
            "WORDPERCH_WEB_DIR=/opt/wordperch/web"
            "WORDPERCH_BIND_ADDRESS=0.0.0.0"
            "WORDPERCH_PORT=8785"
          ] ++ pkgs.lib.optionals kotlinChild [ "JAVA_HOME=${pkgs.jdk17_headless}/lib/openjdk" ];
        };
      };
    in
    {
      packages = forAllSystems (pkgs: rec {
        wordperch-server = server pkgs;
        wordperch-agent-helpers = agentHelpers pkgs;
        wordperch-image = image pkgs { };
        # Only for tests until M10 slice S8: the image above with a JDK for the Kotlin child.
        wordperch-image-kotlin-child = image pkgs { kotlinChild = true; };
        # Plain nixpkgs, without this flake's overlays: its rustc and LLD are the ones the fixtures were always built with.
        plugin-fixtures = pluginFixtures nixpkgs.legacyPackages.${pkgs.stdenv.hostPlatform.system};
        plugin-kit-templates = pluginKitTemplates nixpkgs.legacyPackages.${pkgs.stdenv.hostPlatform.system};
        default = wordperch-server;
      });

      devShells = forAllSystems (pkgs: {
        # Day-to-day development: nightly, forge, Cranelift and the wild linker. Use tools/dev/cargo.
        default = pkgs.mkShell {
          packages = [ (devToolchain pkgs) pkgs.forge pkgs.wild pkgs.bacon pkgs.watchexec pkgs.systemfd pkgs.cargo-sweep ]
            ++ commonTools pkgs;
          WORDPERCH_RUST_SHELL = "dev";
          WORDPERCH_PDFIUM_LIBRARY = pdfiumLibrary pkgs;
          TZDIR = zoneinfo pkgs;
        };
        # The gate: stable LLVM, exactly what ships.
        ci = pkgs.mkShell {
          packages = [ (shipToolchain pkgs) ] ++ commonTools pkgs;
          WORDPERCH_RUST_SHELL = "ci";
          WORDPERCH_PDFIUM_LIBRARY = pdfiumLibrary pkgs;
          TZDIR = zoneinfo pkgs;
        };
      });
    };
}
