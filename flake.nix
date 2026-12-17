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

      commonTools = pkgs: with pkgs; [
        pkg-config
        clang
        cargo-nextest
        cargo-deny
        cargo-hakari
        sqlite
      ];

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
          };
          cargoArtifacts = craneLib.buildDepsOnly common;
        in
        craneLib.buildPackage (common // {
          inherit cargoArtifacts;
          cargoExtraArgs = "--locked --package wordperch-server";
          doCheck = false; # The gate runs the tests with cargo-nextest in the ci shell.
          meta.mainProgram = "wordperch";
        });
    in
    {
      packages = forAllSystems (pkgs: rec {
        wordperch-server = server pkgs;
        default = wordperch-server;
      });

      devShells = forAllSystems (pkgs: {
        # Day-to-day development: nightly, forge, Cranelift and the wild linker. Use tools/dev/cargo.
        default = pkgs.mkShell {
          packages = [ (devToolchain pkgs) pkgs.forge pkgs.wild pkgs.bacon pkgs.watchexec pkgs.systemfd pkgs.cargo-sweep ]
            ++ commonTools pkgs;
          WORDPERCH_RUST_SHELL = "dev";
        };
        # The gate: stable LLVM, exactly what ships.
        ci = pkgs.mkShell {
          packages = [ (shipToolchain pkgs) ] ++ commonTools pkgs;
          WORDPERCH_RUST_SHELL = "ci";
        };
      });
    };
}
