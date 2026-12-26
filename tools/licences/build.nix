# The notices of everything a bundle ships (#347), as the files of share/wordperch/licences. licences.py collects them
# and fails when a part has none. Nothing is downloaded beyond what the bundle's own programs are built from.
{ pkgs, cpu, target, toolchain, server, serverCrates, guests, guestCrates, address, pdfium, version, nixpkgs }:
let
  inherit (pkgs) lib;
  tool = lib.fileset.toSource { root = ./.; fileset = lib.fileset.unions [ ./licences.py ./parts.toml ./texts ]; };
  parts = lib.importTOML ./parts.toml;
  package = name: if name == "gcc" then target.stdenv.cc.cc else target.${name};
  described = name: let one = package name; in {
    inherit (one) version;
    urls = one.src.urls or [ ];
    hash = one.src.outputHash or null;
    patches = map (patch: lib.removePrefix "${nixpkgs}/" (builtins.unsafeDiscardStringContext (toString patch))) (one.patches or [ ]);
  };
  packages = pkgs.writeText "wordperch-bundle-packages.json"
    (builtins.toJSON (lib.mapAttrs (name: _: described name) parts.library // { nixpkgs = nixpkgs.rev; }));
in
{
  # The build fails when a library of the bundle has another version than the one whose licence was read.
  notices = pkgs.runCommand "wordperch-bundle-licences-${cpu}" { nativeBuildInputs = [ toolchain pkgs.python3 ]; } ''
    mkdir -p $out
    collect() { python3 ${tool}/licences.py "$@"; }
    export CARGO_HOME=$TMPDIR/cargo CARGO_NET_OFFLINE=true
    mkdir $CARGO_HOME

    cp -r --no-preserve=mode ${server} server
    cp --no-preserve=mode ${serverCrates}/config.toml $CARGO_HOME/config.toml
    (cd server
      cargo tree --offline --locked --edges normal --prefix none --target ${cpu}-unknown-linux-gnu --format '{p}' \
        --package wordperch-server --package wordperch-content-helper --package wordperch-manager-cli
    ) >tree
    (cd server && cargo metadata --offline --locked --format-version 1) >metadata
    collect crates --title "The Rust crates inside wordperch, wordperch-content-helper and wordperch-manager." \
      --tree tree --metadata metadata $out/rust-programs.txt

    cp -r --no-preserve=mode ${guests} guests
    printf '[source.crates-io]\nreplace-with = "here"\n[source.here]\ndirectory = "${guestCrates}"\n' >$CARGO_HOME/config.toml
    (cd guests
      cargo tree --offline --locked --edges normal --prefix none --target wasm32-unknown-unknown --format '{p}' \
        --workspace --exclude wordperch-plugin-cli
    ) >tree
    (cd guests && cargo metadata --offline --locked --format-version 1) >metadata
    collect crates --title "The Rust crates inside WordPerch's plugins." --tree tree --metadata metadata $out/rust-plugins.txt

    cp --no-preserve=mode ${toolchain}/share/doc/rust/COPYRIGHT-library.html $out/rust-library.html
    collect libraries --packages ${packages} --folder ${pdfium} $out/pdfium.txt
    collect sources --packages ${packages} --version ${version} $out/SOURCES.txt
    cp --no-preserve=mode ${address}/share/wordperch/licences/wordperch-address.txt $out/
    cat ${../../LICENSE} - ${tool}/texts/followed.txt <<<"" >$out/wordperch.txt
    cp --no-preserve=mode ${tool}/texts/go.txt ${tool}/texts/web-fonts.txt $out/
    cp --no-preserve=mode ${tool}/texts/tzdata.txt $out/time-zones.txt
    {
      echo "Mozilla's list of certificate authorities, as PEM. Its source is ${lib.head target.cacert.src.urls}"
      echo
      cat ${tool}/texts/cacert.txt
      echo
      cat ${tool}/texts/MPL-2.0.txt
    } >$out/certificates.txt
    # zig links these into wordperch, wordperch-content-helper and wordperch-manager.
    {
      echo "LLVM's C++ library, unwinder and compiler runtime, and the start files of the GNU C Library, are inside"
      echo "wordperch, wordperch-content-helper and wordperch-manager."
      for part in libcxx/LICENSE.TXT libcxxabi/LICENSE.TXT libunwind/LICENSE.TXT libc/glibc/LICENSES; do
        printf '\n%s\n\n' "''${part%/*}"
        cat ${pkgs.zig}/lib/zig/$part
      done
      printf '\n'
      cat ${tool}/texts/LGPL-2.1.txt
    } >$out/c-runtime.txt
  '';

  check = tree: "${pkgs.python3}/bin/python3 ${tool}/licences.py check ${tree}";

  # The source that SOURCES.txt promises beside each bundle. Building this downloads about 150 MB of archives.
  sources = pkgs.runCommand "wordperch-bundle-sources" { } (''
    mkdir -p $out
  '' + lib.concatMapStrings (name: let one = package name; in ''
    mkdir -p $out/${name}/patches
    cp ${one.src} $out/${name}/${baseNameOf (lib.head one.src.urls)}
    ${lib.concatMapStrings (patch: "cp ${patch} $out/${name}/patches/\n") (one.patches or [ ])}
  '') (lib.attrNames (lib.filterAttrs (_: one: one.source or false) parts.library)));
}
