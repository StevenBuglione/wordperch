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

      # The plugin guests (#269): the `wordperch-plugin` command, built natively, and every test fixture under
      # plugins/fixtures, built for wasm32-unknown-unknown with nixpkgs' rustc and packed by that command. The result is
      # `<name>/<name>.wasm` for each fixture and their SHA256SUMS, which `plugins/fixtures/build --check` compares with
      # the committed copies. Crates come from plugins/Cargo.lock; nothing else is downloaded.
      pluginFixtures = pkgs: pkgs.stdenv.mkDerivation {
        pname = "wordperch-plugin-fixtures";
        version = pkgs.lib.trim (builtins.readFile ./gradle/wordperch-version.txt);
        src = pkgs.lib.fileset.toSource {
          root = ./plugins;
          fileset = pkgs.lib.fileset.difference
            (pkgs.lib.fileset.unions [ ./plugins/Cargo.toml ./plugins/Cargo.lock ./plugins/wit ./plugins/sdk ./plugins/fixtures ])
            (pkgs.lib.fileset.unions [
              (pkgs.lib.fileset.fileFilter (file: file.hasExt "wasm") ./plugins/fixtures)
              (pkgs.lib.fileset.maybeMissing ./plugins/fixtures/SHA256SUMS)
            ]);
        };
        cargoDeps = pkgs.rustPlatform.importCargoLock { lockFile = ./plugins/Cargo.lock; };
        nativeBuildInputs = [ pkgs.rustPlatform.cargoSetupHook pkgs.rustc pkgs.cargo ];
        # nixpkgs builds rustc without its own copy of LLD, so Wasm links with the wasm-ld from the lld package.
        CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER = "${pkgs.lld}/bin/wasm-ld";
        buildPhase = ''
          runHook preBuild
          cargo build --offline --locked --release --package wordperch-plugin-cli
          fixtures=()
          for dir in fixtures/*/; do
            [[ -f $dir/plugin.json ]] && fixtures+=("$(basename "$dir")")
          done
          cargo build --offline --locked --release --target wasm32-unknown-unknown \
            $(printf -- '--package wordperch-fixture-%s ' "''${fixtures[@]}")
          for name in "''${fixtures[@]}"; do
            mkdir -p "$out/$name"
            # A fixture the server must refuse lists `--unchecked` in its pack-flags file.
            flags=()
            [[ -f fixtures/$name/pack-flags ]] && read -ra flags <"fixtures/$name/pack-flags"
            target/release/wordperch-plugin pack --fixture "''${flags[@]}" \
              "target/wasm32-unknown-unknown/release/wordperch_fixture_''${name//-/_}.wasm" \
              "fixtures/$name/plugin.json" "$out/$name/$name.wasm"
          done
          (cd "$out" && sha256sum -- */*.wasm >SHA256SUMS)
          runHook postBuild
        '';
        installPhase = "runHook preInstall; runHook postInstall";
        doCheck = false; # The guests' tests run natively: plugins/fixtures/build --check and tools/dev/rust-gate.
        meta.description = "WordPerch's plugin test fixtures as packages";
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
          doCheck = false; # The gate runs the tests with cargo-nextest in the ci shell.
          # The agent runtime's helpers beside the server, where it and a Preview build find them without Gradle.
          postInstall = ''
            mkdir -p $out/libexec/wordperch
            ln -s ${agentHelpers pkgs}/libexec/wordperch/agent $out/libexec/wordperch/agent
          '';
          meta.mainProgram = "wordperch";
        });
    in
    {
      packages = forAllSystems (pkgs: rec {
        wordperch-server = server pkgs;
        wordperch-agent-helpers = agentHelpers pkgs;
        # Plain nixpkgs, without this flake's overlays: its rustc and LLD are the ones the fixtures were always built with.
        plugin-fixtures = pluginFixtures nixpkgs.legacyPackages.${pkgs.stdenv.hostPlatform.system};
        default = wordperch-server;
      });

      devShells = forAllSystems (pkgs: {
        # Day-to-day development: nightly, forge, Cranelift and the wild linker. Use tools/dev/cargo.
        default = pkgs.mkShell {
          packages = [ (devToolchain pkgs) pkgs.forge pkgs.wild pkgs.bacon pkgs.watchexec pkgs.systemfd pkgs.cargo-sweep ]
            ++ commonTools pkgs;
          WORDPERCH_RUST_SHELL = "dev";
          WORDPERCH_PDFIUM_LIBRARY = pdfiumLibrary pkgs;
        };
        # The gate: stable LLVM, exactly what ships.
        ci = pkgs.mkShell {
          packages = [ (shipToolchain pkgs) ] ++ commonTools pkgs;
          WORDPERCH_RUST_SHELL = "ci";
          WORDPERCH_PDFIUM_LIBRARY = pdfiumLibrary pkgs;
        };
      });
    };
}
