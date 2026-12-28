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
      # Everything that is checked by the gate or shipped. Named once: rust-gate and builder-setup read it here.
      stableRust = pkgs: pkgs.rust-bin.stable."1.100.1".minimal;
      stableToolchain = pkgs: more: (stableRust pkgs).override {
        extensions = [ "rustfmt" "clippy" ] ++ more;
        targets = [ "wasm32-wasip2" ];
      };
      shipToolchain = pkgs: stableToolchain pkgs [ ];
      # The same compiler with the LLVM tools the gate's coverage step reads its counts with (tools/dev/coverage).
      gateToolchain = pkgs: stableToolchain pkgs [ "llvm-tools" ];

      # Its own test suite fails in the Nix sandbox at this nixpkgs revision; the program works.
      coverageTool = pkgs: pkgs.cargo-llvm-cov.overrideAttrs { doCheck = false; };

      # The programs of a bundle (#343), for both processors, from one x86-64 or ARM builder.
      bundleToolchain = pkgs: (stableRust pkgs).override {
        targets = map (cpu: "${cpu}-unknown-linux-gnu") bundleProcessors;
      };
      bundleProcessors = [ "x86_64" "aarch64" ];
      # The oldest glibc a bundle's programs start on: Debian 10, Ubuntu 20.04, RHEL 8 and everything since.
      bundleGlibc = "2.28";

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
      # launcher, OpenCode's key relay, WordPerch's tools and their bridge, for each Linux architecture an engine runs. They have no
      # dependencies and nothing is downloaded. The server package carries them in
      # libexec/wordperch/agent/<program>-linux-<arch>.
      agentHelpers = pkgs: pkgs.buildGoModule {
        pname = "wordperch-agent-helpers";
        version = pkgs.lib.trim (builtins.readFile ./VERSION);
        src = pkgs.lib.fileset.toSource {
          root = ./tools/dev/opencode;
          fileset = pkgs.lib.fileset.unions (map (p: ./tools/dev/opencode + "/${p}")
            [ "go.mod" "egress" "prepare" "claudelaunch" "relay" "tools" "bridge" "terminal" ]);
        };
        vendorHash = null;
        env.CGO_ENABLED = "0";
        buildPhase = ''
          runHook preBuild
          for arch in amd64 arm64; do
            for program in egress prepare claudelaunch relay tools bridge terminal; do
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
        (member: !(lib.hasInfix "*" member) && !(builtins.elem member [ "sdk/rust" "sdk/library" "sdk/harness" "sdk/cli" ]))
        (builtins.fromTOML (builtins.readFile ./plugins/Cargo.toml)).workspace.members;
      # The guests' workspace as the Nix builds see it: sources, manifests and the lock, never a built package.
      pluginSources = lib: lib.fileset.difference
        (lib.fileset.unions ([
          ./plugins/Cargo.toml ./plugins/Cargo.lock ./plugins/wit ./plugins/draft ./plugins/sdk ./plugins/fixtures ./plugins/samples
        ] ++ map
          (member: lib.fileset.fileFilter
            (file: file.hasExt "rs" || builtins.elem file.name [ "Cargo.toml" "plugin.json" "pack-flags" ])
            (./plugins + "/${member}"))
          (scaffoldedPlugins lib)))
        (lib.fileset.unions [
          (lib.fileset.fileFilter (file: file.hasExt "wasm") ./plugins)
          (lib.fileset.maybeMissing ./plugins/fixtures/SHA256SUMS)
        ]);

      # The guests' libraries, compiled once: every crate of plugins/Cargo.lock as the two builds below use it, from empty
      # stand-ins for the guests' own sources. Only a manifest or the lock changes it, so editing a plugin or the SDK
      # doesn't compile the libraries again. `$out` is a target folder without the guests' own crates, whose stand-ins
      # must never pass for the real ones.
      guestLibraries = pkgs: pkgs.stdenv.mkDerivation {
        pname = "wordperch-guest-libraries";
        version = "1";
        src = (crane.mkLib pkgs).mkDummySrc {
          src = pkgs.lib.fileset.toSource { root = ./plugins; fileset = pluginSources pkgs.lib; };
        };
        cargoDeps = pkgs.rustPlatform.importCargoLock { lockFile = ./plugins/Cargo.lock; };
        nativeBuildInputs = [ pkgs.rustPlatform.cargoSetupHook pkgs.rustc pkgs.cargo pkgs.clippy pkgs.jq pkgs.zstd ];
        CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER = "${pkgs.lld}/bin/wasm-ld";
        buildPhase = ''
          runHook preBuild
          ours=$(cargo metadata --offline --locked --no-deps --format-version 1 | jq -r '.packages[].name')
          cargo build --offline --locked --release --package wordperch-plugin-cli
          cargo build --offline --locked --package wordperch-plugin-cli
          wasm() { cargo build --offline --locked --release --target wasm32-unknown-unknown "$@"; }
          wasm $(printf -- '--package %s ' $(grep '^wordperch-fixture-' <<<"$ours"))
          # One at a time, as they are built later: Cargo unifies the features of what it builds together.
          for crate in $ours; do
            [[ $crate == wordperch-fixture-* ]] && continue
            [[ $crate == wordperch-plugin-cli ]] || wasm --lib --package "$crate"
            cargo test --offline --locked --no-run --package "$crate"
            cargo clippy --offline --locked --all-targets --package "$crate"
          done
          for crate in $ours; do
            find target -depth \( -name "$crate" -o -name "$crate-*" -o -name "''${crate//-/_}-*" -o -name "lib''${crate//-/_}*" \
              -o -name "''${crate//-/_}.*" \) -exec rm -rf {} +
          done
          runHook postBuild
        '';
        installPhase = ''
          mkdir -p "$out"
          tar --zstd -cf "$out/target.tar.zst" -C target .
        '';
        doCheck = false;
        dontFixup = true;
        meta.description = "The libraries of WordPerch's plugin guests, compiled";
      };

      # Unpacks them into a target folder. Their dates become now: the build has only just copied the crates' sources, and
      # Cargo would compile a library again when a source looks newer.
      useGuestLibraries = pkgs: pkgs.writeShellScript "use-guest-libraries" ''
        mkdir -p "$1"
        ${pkgs.zstd}/bin/zstd -dc ${guestLibraries pkgs}/target.tar.zst | tar -xf - -C "$1"
        find "$1" -exec touch -h -d "@$(date +%s)" {} +
      '';

      # The plugin guests (#269): the `wordperch-plugin` command, built natively, and every package under plugins, built
      # for wasm32-unknown-unknown with nixpkgs' rustc and packed by that command. `$out` mirrors plugins/: each test
      # fixture's `fixtures/<name>/<name>.wasm` (packed with --fixture),
      # each sample's `samples/<dir>/<plugin id>.wasm` and each scaffolded plugin's `<dir>/<plugin id>.wasm`, with
      # `fixtures/SHA256SUMS` over all of them, which `plugins/fixtures/build --check` compares with the committed copies.
      # Crates come from plugins/Cargo.lock; nothing else is downloaded.
      pluginFixtures = pkgs: pkgs.stdenv.mkDerivation {
        pname = "wordperch-plugin-fixtures";
        version = pkgs.lib.trim (builtins.readFile ./VERSION);
        src = pkgs.lib.fileset.toSource { root = ./plugins; fileset = pluginSources pkgs.lib; };
        scaffolded = map (member: member + "/") (scaffoldedPlugins pkgs.lib);
        cargoDeps = pkgs.rustPlatform.importCargoLock { lockFile = ./plugins/Cargo.lock; };
        nativeBuildInputs = [ pkgs.rustPlatform.cargoSetupHook pkgs.rustc pkgs.cargo ];
        # nixpkgs builds rustc without its own copy of LLD, so Wasm links with the wasm-ld from the lld package.
        CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER = "${pkgs.lld}/bin/wasm-ld";
        buildPhase = ''
          runHook preBuild
          ${useGuestLibraries pkgs} target
          cargo build --offline --locked --release --package wordperch-plugin-cli
          # Each package: its directory, crate and output path. A fixture's crate and file are named for its directory;
          # anything else names its crate in Cargo.toml and its file for its plugin id.
          dirs=() crates=() files=()
          for dir in fixtures/*/ samples/*/ $scaffolded; do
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
          (cd "$out/fixtures" && sha256sum -- */*.wasm ../samples/*/*.wasm \
            $(for dir in $scaffolded; do echo "../$dir*.wasm"; done) >SHA256SUMS)
          runHook postBuild
        '';
        installPhase = "runHook preInstall; runHook postInstall";
        doCheck = false; # The guests' tests run natively: plugins/fixtures/build --check and tools/dev/rust-gate.
        meta.description = "WordPerch's plugin test fixtures as packages";
      };

      # The plugin kit, checked (#269, #309), with every kind of plugin in plugins/sdk/cli/templates. `$out/member` holds the
      # packages of plugins scaffolded into the guests' workspace, under a short name and a 40-character one; they pass
      # rustfmt, clippy, their tests and `wordperch-plugin check`. `$out/alone` holds the packages of plugins made as an
      # outside author makes them: the SDK and the command come from the crates `cargo package` makes, unpacked away from
      # the repository, and `wordperch-plugin test` does the rest. `$out/broken.txt` is what it says about a plugin that
      # breaks its contract. The two halves share nothing, so Nix builds them side by side. Offline: plugins/Cargo.lock's
      # crates and plain nixpkgs only. Built by tests/integration/test_plugin_kit.py.
      pluginKitTemplates = pkgs: pkgs.runCommand "wordperch-plugin-kit-templates" { } ''
        mkdir -p "$out"
        ln -s ${pluginKitHalf pkgs "alone" pluginKitAlone}/* ${pluginKitHalf pkgs "member" pluginKitMember}/* "$out/"
      '';
      pluginSdk = pkgs: pkgs.stdenv.mkDerivation {
        name = "wordperch-plugin-sdk";
        src = pkgs.lib.fileset.toSource {
          root = ./.;
          fileset = pkgs.lib.fileset.unions [
            (pluginSources pkgs.lib) ./tools/plugin-kit/export-sdk ./tools/plugin-kit/revision
            ./tools/plugin-kit/plugin.schema.json ./tools/plugin-kit/view.schema.json
            ./LICENSE ./flake.lock ./crates/plugins/src/manifest.rs
          ];
        };
        cargoRoot = "plugins";
        cargoDeps = pkgs.rustPlatform.importCargoLock { lockFile = ./plugins/Cargo.lock; };
        nativeBuildInputs = [ pkgs.rustPlatform.cargoSetupHook pkgs.rustc pkgs.cargo pkgs.lld ];
        buildPhase = "bash tools/plugin-kit/export-sdk";
        dontInstall = true;
        dontFixup = true;
      };
      pluginKitAlone = pkgs: ''
        outside=$NIX_BUILD_TOP/outside
        mkdir -p "$outside"
        (cd ${pluginSdk pkgs} && sha256sum -c SHA256SUMS && tar -xzf ./*.tar.gz -C "$outside")
        mv plugins "$NIX_BUILD_TOP/hidden-plugins"
        cd "$outside"
        sha256sum -c --quiet SHA256SUMS
        # One target folder for the command and every plugin, so each library compiles once at most.
        export CARGO_TARGET_DIR=$outside/target
        ${useGuestLibraries pkgs} "$CARGO_TARGET_DIR"
        cargo build --offline --locked --manifest-path sdk/cli/Cargo.toml
        command=$outside/wordperch-plugin
        cp "$CARGO_TARGET_DIR/debug/wordperch-plugin" "$command"
        cd "$outside"
        for kind in $kinds; do
          "$command" new "$kind" "alone-$kind" --sdk "$outside/sdk"
          cd "alone-$kind"
          sed -i 's/"author": ""/"author": "Independent author"/' plugin.json
          "$command" test --offline
          cargo fmt --check
          cargo clippy --offline --all-targets -- -D warnings
          package="$CARGO_TARGET_DIR/wordperch/alone-$kind.wasm"
          "$command" check "$package"
          "$command" catalog Independent catalog.json "example/alone-$kind@sha256:$(printf '%064d' 1)=$package"
          cp "$package" "$out/alone/"
          cd ..
        done
        "$command" repo init school-tools
        (
          cd school-tools
          "$command" new library school-reference
          "$command" repo validate
          "$command" test --offline plugins/school-reference
          printf 'wrong SDK' > sdk.lock
          if "$command" repo validate; then exit 1; fi
        )
        cd alone-reading-aloud
        sed -i 's/speech::voices(.*)$/Ok(Vec::new())/' src/lib.rs
        if "$command" test --offline 2>"$out/broken.txt"; then
          echo "a plugin that breaks its contract passed" >&2
          exit 1
        fi
      '';
      # Plugins in the guests' own workspace.
      pluginKitMember = pkgs: ''
        cd plugins
        ${useGuestLibraries pkgs} target
        cargo build --offline --locked --release --package wordperch-plugin-cli
        names=()
        for kind in $kinds; do
          for name in "kit-$kind" "''${kind:0:1}''${kind: -1}-abcdefghij-klmnopqrst-uvwxyzabcd-efgh"; do
            target/release/wordperch-plugin new --workspace .. "$kind" "$name"
            names+=("$name")
          done
        done
        packages=$(printf -- '--package %s ' "''${names[@]}")
        # The new members join Cargo.lock here; they add no crate the lock doesn't already have.
        cargo fmt --check $packages
        cargo clippy --offline --no-deps --all-targets $packages -- -D warnings
        cargo test --offline $packages
        for name in "''${names[@]}"; do
          cargo build --offline --release --target wasm32-unknown-unknown --package "$name"
          target/release/wordperch-plugin pack \
            "target/wasm32-unknown-unknown/release/''${name//-/_}.wasm" "$name/plugin.json" "$out/member/$name.wasm"
          target/release/wordperch-plugin check "$name" "$out/member/$name.wasm"
        done
      '';
      pluginKitHalf = pkgs: half: script: pkgs.stdenv.mkDerivation {
        pname = "wordperch-plugin-kit-${half}";
        version = pkgs.lib.trim (builtins.readFile ./VERSION);
        src = pkgs.lib.fileset.toSource {
          root = ./.;
          fileset = pkgs.lib.fileset.unions [ (pluginSources pkgs.lib) ./clippy.toml ./rustfmt.toml ];
        };
        cargoRoot = "plugins";
        cargoDeps = pkgs.rustPlatform.importCargoLock { lockFile = ./plugins/Cargo.lock; };
        nativeBuildInputs = [
          pkgs.rustPlatform.cargoSetupHook pkgs.rustc pkgs.cargo pkgs.rustfmt pkgs.clippy
        ];
        CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_LINKER = "${pkgs.lld}/bin/wasm-ld";
        buildPhase = ''
          runHook preBuild
          mkdir -p "$out/${half}"
          kinds=$(cd plugins/sdk/cli/templates && for kind in */kind.json; do dirname "$kind"; done)
          ${script pkgs}
          runHook postBuild
        '';
        installPhase = "runHook preInstall; runHook postInstall";
        doCheck = false; # The build is the check.
        meta.description = "WordPerch's plugin kit, inside and outside the repository, built and checked";
      };

      # This is the independently built, reviewed collection. Verify the entire closure before packaging.
      pluginShelf = pkgs:
        let
          src = pkgs.lib.fileset.toSource { root = ./plugins; fileset = pkgs.lib.fileset.unions [ ./plugins/shelf ./plugins/shelf.lock ./plugins/fixtures/SHA256SUMS ]; };
        in
        pkgs.runCommandLocal "wordperch-plugin-shelf" { nativeBuildInputs = [ pkgs.python3 ]; } ''
          python3 ${./tools/plugin-kit/check-shelf} ${src}
          cp -r ${src}/shelf $out
        '';

      # What the Rust builds below compile from.
      serverSources = pkgs: pkgs.lib.fileset.toSource {
        root = ./.;
        fileset = pkgs.lib.fileset.unions [
          ./Cargo.toml
          ./Cargo.lock
          ./.cargo/config.toml
          ./crates
          ./tools/board
          ./xtask
          # wordperch-plugins generates its host bindings from the plugin API's WIT at build time.
          ./plugins/wit
          ./plugins/draft
          ./plugins/draft/allowed.sha256
          ./plugins/fixtures/SHA256SUMS
          ./plugins/shelf/blocked.json
          # What each plugin on the shelf is called, for a server whose shelf is missing.
          ./plugins/shelf/shelf.json
          # The host and the SDK read one definition of what a plugin declares.
          ./plugins/sdk/rust/src/manifest/backup.rs
          ./plugins/sdk/rust/src/manifest/declared.rs
          ./plugins/sdk/rust/src/manifest/facts.rs
          ./plugins/sdk/rust/src/manifest/harness.rs
          ./plugins/sdk/rust/src/manifest/music.rs
          ./plugins/sdk/rust/src/manifest/pages.rs
          ./plugins/sdk/rust/src/manifest/protocol.rs
          ./plugins/sdk/rust/src/manifest/supply.rs
          ./plugins/sdk/rust/src/manifest/terminal.rs
          ./plugins/sdk/rust/src/manifest/thinking.rs
          ./plugins/sdk/rust/src/manifest/video.rs
          ./plugins/sdk/rust/src/manifest/voice.rs
          ./plugins/sdk/rust/src/speech/places.rs
          ./plugins/sdk/cli/src/release.rs
          ./plugins/sdk/cli/src/release
          ./plugins/sdk/harness/src/checks.rs
          ./plugins/contract-fixtures/realtime.rs
          ./VERSION
          (pkgs.lib.fileset.maybeMissing ./CHANGELOG.md)
        ];
      };

      # The letters of the web reader (#351): Noto's scripts, which its own two typefaces don't have, in the 713 small files
      # Flutter's web engine asks for one by one when a page needs them. tools/dev/flutter-reader puts them beside the
      # reader, so a browser never asks anyone but the reader's own server. The fonts come from the pinned nixpkgs.
      readerLetters = pkgs:
        let
          cutter = pkgs.lib.fileset.toSource {
            root = ./tools/letters;
            fileset = pkgs.lib.fileset.unions [ ./tools/letters/cut.py ./tools/letters/table.py ./tools/letters/table.txt ./tools/letters/OFL.txt ];
          };
        in
        pkgs.runCommand "wordperch-reader-letters"
          { nativeBuildInputs = [ (pkgs.python3.withPackages (python: [ python.fonttools python.brotli ])) ]; } ''
          mkdir -p "$out"
          python3 ${cutter}/cut.py ${cutter}/table.txt ${pkgs.noto-fonts}/share/fonts/noto \
            ${pkgs.noto-fonts-cjk-sans}/share/fonts/opentype/noto-cjk/NotoSansCJK-VF.otf.ttc ${cutter}/OFL.txt "$out"
        '';

      server = pkgs:
        let
          craneLib = (crane.mkLib pkgs).overrideToolchain (_: shipToolchain pkgs);
          common = {
            src = serverSources pkgs;
            pname = "wordperch-server";
            version = pkgs.lib.trim (builtins.readFile ./VERSION);
            strictDeps = true;
            cargoExtraArgs = "--locked --package wordperch-server --package wordperch-content-helper";
            nativeBuildInputs = [ pkgs.pkg-config pkgs.lld ];
            RUSTFLAGS = "-C link-arg=-fuse-ld=lld";
            WORDPERCH_PDFIUM_LIBRARY = pdfiumLibrary pkgs;
          };
          cargoArtifacts = craneLib.buildDepsOnly common;
        in
        craneLib.buildPackage (common // {
          inherit cargoArtifacts;
          # The content helper ships beside `wordperch`, which starts it for each native book-format job.
          nativeBuildInputs = common.nativeBuildInputs ++ [ pkgs.makeBinaryWrapper ];
          doCheck = false; # The gate runs the tests with cargo-nextest in the ci shell.
          # The agent runtime's helpers beside the server, where it and a Preview build find them.
          postInstall = ''
            mkdir -p $out/libexec/wordperch
            ln -s ${agentHelpers pkgs}/libexec/wordperch/agent $out/libexec/wordperch/agent
            mkdir -p $out/share/wordperch
            ln -s ${pluginShelf pkgs} $out/share/wordperch/shelf
            wrapProgram $out/bin/wordperch --set TZDIR ${zoneinfo pkgs}
            # A server without its whole plugin shelf can't put plugins back after an upgrade or a restore (#349).
            $out/bin/wordperch plugins shelf
          '';
          meta.mainProgram = "wordperch";
        });

      # A bundle's programs (#343): the server, its content helper and the manager as ordinary Linux programs that use the
      # host's own glibc, 2.28 or newer, instead of the Nix store's. zig brings the old glibc's symbols and links C++
      # statically, and builds for either processor. docs/v2.0/platform/server-manager.md records why.
      bundlePrograms = pkgs: cpu:
        let
          craneLib = (crane.mkLib pkgs).overrideToolchain (_: bundleToolchain pkgs);
          target = "${cpu}-unknown-linux-gnu";
          build = "cargo zigbuild --release --locked --target ${target}.${bundleGlibc} "
            + "--package wordperch-server --package wordperch-content-helper --package wordperch-manager-cli";
          common = {
            src = serverSources pkgs;
            pname = "wordperch-bundle-programs-${cpu}";
            version = pkgs.lib.trim (builtins.readFile ./VERSION);
            strictDeps = true;
            doCheck = false;
            nativeBuildInputs = [ pkgs.cargo-zigbuild pkgs.zig ];
            CARGO_PROFILE_RELEASE_STRIP = "symbols";
            # UnRAR asks which processor it runs on through a symbol of the compiler's runtime, which zig's own lacks.
            RUSTFLAGS = pkgs.lib.optionalString (cpu == "x86_64")
              "-C link-arg=${pkgs.llvmPackages.compiler-rt}/lib/linux/libclang_rt.builtins-x86_64.a";
            preBuild = "export HOME=$TMPDIR ZIG_GLOBAL_CACHE_DIR=$TMPDIR/zig ZIG_LOCAL_CACHE_DIR=$TMPDIR/zig";
          };
        in
        craneLib.mkCargoDerivation (common // {
          cargoArtifacts = craneLib.buildDepsOnly (common // { buildPhaseCargoCommand = build; });
          buildPhaseCargoCommand = build;
          doInstallCargoArtifacts = false;
          dontFixup = true;
          installPhaseCommand = ''
            install -Dm755 -t $out/bin target/${target}/release/wordperch
            install -Dm755 -t $out/libexec/wordperch \
              target/${target}/release/wordperch-content-helper target/${target}/release/wordperch-manager
          '';
        });

      # The program that makes the secure address (#345). Only bundles carry it.
      addressProgram = pkgs: import ./programs/address/build.nix { inherit pkgs; version = pkgs.lib.trim (builtins.readFile ./VERSION); };

      # pdfium and every library it needs, with the glibc and loader they were built against, in one flat folder. The
      # content helper runs through that loader, so the host's libraries never matter to it.
      bundlePdfium = pkgs: cpu:
        let target = nixpkgs.legacyPackages."${cpu}-linux";
        in pkgs.runCommand "wordperch-bundle-pdfium-${cpu}" { nativeBuildInputs = [ pkgs.patchelf ]; } ''
          mkdir -p $out
          take() {
            local name=''${1##*/} needed dir
            [[ -e $out/$name ]] && return
            cp -L "$1" "$out/$name" && chmod 755 "$out/$name"
            for needed in $(patchelf --print-needed "$1"); do
              for dir in ''${1%/*} $(patchelf --print-rpath "$1" | tr : ' ') ${target.glibc}/lib ${target.stdenv.cc.cc.lib}/lib; do
                [[ -e $dir/$needed ]] && { take "$dir/$needed"; continue 2; }
              done
              echo "$name needs $needed, which isn't in its closure" >&2
              exit 1
            done
          }
          take ${target.pdfium}/lib/libpdfium.so
          for name in libdl.so.2 libpthread.so.0 librt.so.1; do take ${target.glibc}/lib/$name; done
          for file in $out/*; do
            case ''${file##*/} in ld-linux-*) ;; *) patchelf --remove-rpath "$file" ;; esac
          done
        '';

      # The notices of what a bundle ships (#347), read from the same sources and crates the programs are built from.
      bundleLicences = pkgs: cpu:
        let craneLib = (crane.mkLib pkgs).overrideToolchain (_: bundleToolchain pkgs);
        in import ./tools/licences/build.nix {
          inherit pkgs cpu nixpkgs;
          target = nixpkgs.legacyPackages."${cpu}-linux";
          toolchain = bundleToolchain pkgs;
          server = serverSources pkgs;
          serverCrates = craneLib.vendorCargoDeps { src = serverSources pkgs; };
          guests = pkgs.lib.fileset.toSource { root = ./plugins; fileset = pluginSources pkgs.lib; };
          guestCrates = pkgs.rustPlatform.importCargoLock { lockFile = ./plugins/Cargo.lock; };
          address = (addressProgram pkgs).program cpu;
          pdfium = bundlePdfium pkgs cpu;
          version = pkgs.lib.trim (builtins.readFile ./VERSION);
        };

      # A bundle's files as one plain folder without links, laid out as the package above so the server finds everything
      # beside itself. The web reader goes in web/ from `tools/dev/flutter-reader`; tools/release/bundle adds it and
      # packs. The helper's launcher uses only the shell's own words: the server starts it with an empty environment.
      bundleTree = pkgs: cpu:
        let
          loader = { x86_64 = "ld-linux-x86-64.so.2"; aarch64 = "ld-linux-aarch64.so.1"; }.${cpu};
          engine = { x86_64 = "amd64"; aarch64 = "arm64"; }.${cpu};
        in pkgs.runCommand "wordperch-bundle-tree-${cpu}" { } ''
          mkdir -p $out/bin $out/lib $out/libexec/wordperch/agent $out/share/wordperch
          cp ${bundlePrograms pkgs cpu}/bin/wordperch $out/bin/
          cp ${bundlePrograms pkgs cpu}/libexec/wordperch/wordperch-content-helper $out/libexec/wordperch/
          cp ${agentHelpers pkgs}/libexec/wordperch/agent/*-linux-${engine} $out/libexec/wordperch/agent/
          cp ${(addressProgram pkgs).program cpu}/libexec/wordperch/wordperch-address $out/libexec/wordperch/
          cp -r ${(bundleLicences pkgs cpu).notices} $out/share/wordperch/licences
          cp -rL ${bundlePdfium pkgs cpu} $out/lib/pdfium
          cp -rL ${pluginShelf pkgs} $out/share/wordperch/shelf
          cp -rL ${zoneinfo pkgs} $out/share/wordperch/zoneinfo
          chmod -R u+w $out
          rm -rf $out/share/wordperch/zoneinfo/{posix,right}
          cp ${pkgs.cacert}/etc/ssl/certs/ca-bundle.crt $out/share/wordperch/ca-certificates.crt
          cat > $out/bin/wordperch-content-helper <<'EOF'
          #!/bin/sh
          here=''${0%/*}/..
          export WORDPERCH_PDFIUM_LIBRARY="$here/lib/pdfium/libpdfium.so"
          exec "$here/lib/pdfium/${loader}" --library-path "$here/lib/pdfium" "$here/libexec/wordperch/wordperch-content-helper" "$@"
          EOF
          chmod 755 $out/bin/wordperch-content-helper
          test -z "$(find $out -type l)"
        '';

      # The server's container image (#270, M10 decision D10): the package above as the service user 10001 with its
      # state, assets and secrets folders, the CA bundle, the time zones and a small shell for operators' commands,
      # laid out as deploy/Dockerfile's image was. The web reader goes in /opt/wordperch/web from
      # `tools/dev/flutter-reader`, which Nix doesn't build: tests/integration/server_image.py adds it for the restore
      # and container checks.
      image = pkgs: pkgs.dockerTools.buildLayeredImage {
        name = "wordperch";
        contents = [ (server pkgs) pkgs.busybox pkgs.cacert ];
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
          ];
        };
      };
    in
    {
      packages = forAllSystems (pkgs: rec {
        wordperch-server = server pkgs;
        wordperch-agent-helpers = agentHelpers pkgs;
        wordperch-plugin-shelf = pluginShelf pkgs;
        wordperch-image = image pkgs;
        wordperch-bundle-programs-x86_64 = bundlePrograms pkgs "x86_64";
        wordperch-bundle-programs-aarch64 = bundlePrograms pkgs "aarch64";
        wordperch-bundle-tree-x86_64 = bundleTree pkgs "x86_64";
        wordperch-bundle-tree-aarch64 = bundleTree pkgs "aarch64";
        wordperch-bundle-licences-x86_64 = (bundleLicences pkgs "x86_64").notices;
        wordperch-bundle-licences-aarch64 = (bundleLicences pkgs "aarch64").notices;
        wordperch-bundle-sources = (bundleLicences pkgs "x86_64").sources;
        wordperch-address-x86_64 = (addressProgram pkgs).program "x86_64";
        wordperch-address-aarch64 = (addressProgram pkgs).program "aarch64";
        wordperch-address-tests = (addressProgram pkgs).tests;
        wordperch-address-rehearsal = (addressProgram pkgs).rehearsal;
        wordperch-bundle-pdfium-x86_64 = bundlePdfium pkgs "x86_64";
        wordperch-bundle-pdfium-aarch64 = bundlePdfium pkgs "aarch64";
        # Plain nixpkgs, without this flake's overlays: its rustc and LLD are the ones the fixtures were always built with.
        plugin-fixtures = pluginFixtures nixpkgs.legacyPackages.${pkgs.stdenv.hostPlatform.system};
        reader-letters = readerLetters nixpkgs.legacyPackages.${pkgs.stdenv.hostPlatform.system};
        guest-libraries = guestLibraries nixpkgs.legacyPackages.${pkgs.stdenv.hostPlatform.system};
        wordperch-plugin-sdk = pluginSdk nixpkgs.legacyPackages.${pkgs.stdenv.hostPlatform.system};
        plugin-kit-templates = pluginKitTemplates nixpkgs.legacyPackages.${pkgs.stdenv.hostPlatform.system};
        # The S3-compatible servers tests/integration/test_storage_servers.py copies backups to and restores them from.
        storage-servers = pkgs.symlinkJoin {
          name = "wordperch-storage-servers";
          paths = with nixpkgs.legacyPackages.${pkgs.stdenv.hostPlatform.system}; [ garage versitygw ];
        };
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
        # The checks that open the web reader in Chromium and WebKit (tools/dev/test-files run --pages).
        browsers = pkgs.mkShell {
          packages = [ (pkgs.python3.withPackages (python: [ python.playwright ])) ];
          WORDPERCH_BROWSERS = "yes";
          CHROME_BIN = pkgs.lib.getExe pkgs.chromium;
          WEBKIT_BIN = "${pkgs.playwright-driver.passthru.components.webkit}/pw_run.sh";
          # A builder may have no graphics driver, and WebKit stops without one. This one draws in software everywhere.
          __EGL_VENDOR_LIBRARY_FILENAMES = "${pkgs.mesa}/share/glvnd/egl_vendor.d/50_mesa.json";
          LIBGL_DRIVERS_PATH = "${pkgs.mesa}/lib/dri";
          GBM_BACKENDS_PATH = "${pkgs.mesa}/lib/gbm";
          LIBGL_ALWAYS_SOFTWARE = "1";
          # WebKit stops at the first sound when it can't find its decoders, and the reader tries silent ones as it starts.
          GST_PLUGIN_SYSTEM_PATH_1_0 = pkgs.lib.makeSearchPathOutput "out" "lib/gstreamer-1.0" (
            with pkgs.gst_all_1; [ gstreamer gst-plugins-base gst-plugins-good gst-plugins-bad gst-libav ]
          );
        };
        # The gate: stable LLVM, exactly what ships.
        ci = pkgs.mkShell {
          packages = [ (gateToolchain pkgs) (coverageTool pkgs) ] ++ commonTools pkgs;
          WORDPERCH_RUST_SHELL = "ci";
          WORDPERCH_PDFIUM_LIBRARY = pdfiumLibrary pkgs;
          TZDIR = zoneinfo pkgs;
        };
      });
    };
}
