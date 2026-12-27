# The program that makes the secure address (#345), with every licence in it. Go and each module are fixed files, checked
# by hash, so a machine that has them builds without a network. nixpkgs' own Go is older than the last security fix:
# once it isn't, `go` below becomes pkgs.go and go.json goes away.
{ pkgs, version }:
let
  inherit (pkgs) lib;
  pinned = lib.importJSON ./go.json;
  archive = pkgs.fetchurl {
    url = "https://go.dev/dl/go${pinned.version}.linux-amd64.tar.gz";
    inherit (pinned) sha256;
  };
  go = pkgs.runCommand "go-${pinned.version}" { } ''
    mkdir $out && tar -xzf ${archive} -C $out --strip-components=1
  '';
  modules = pkgs.linkFarm "wordperch-address-modules" (lib.mapAttrs (file: sha256: pkgs.fetchurl {
    url = "https://proxy.golang.org/${file}";
    name = lib.replaceStrings [ "/@v/" "/" ] [ "-" "-" ] file;
    inherit sha256;
  }) (lib.importJSON ./modules.json));
  source = lib.fileset.toSource {
    root = ./.;
    fileset = lib.fileset.unions
      [ ./go.mod ./go.sum ./build-tags ./licences (lib.fileset.fileFilter (file: file.hasExt "go") ./.) ];
  };
  prepared = ''
    cp -r ${source} work && chmod -R u+w work && cd work
    export HOME=$TMPDIR GOPATH=$TMPDIR/go GOCACHE=$TMPDIR/cache PATH=${go}/bin:$PATH CGO_ENABLED=0 GOOS=linux
    export GOPROXY=file://${modules} GOSUMDB=off GOTOOLCHAIN=local GOTELEMETRY=off GOENV=off GOFLAGS=-mod=readonly
    tags=$(tr -s ' \n' ',' <build-tags)
  '';
in
{
  program = cpu: pkgs.runCommand "wordperch-address-${cpu}-${version}" { } ''
    ${prepared}
    export GOARCH=${{ x86_64 = "amd64"; aarch64 = "arm64"; }.${cpu}}
    mkdir -p $out/libexec/wordperch $out/share/wordperch/licences
    go build -tags "$tags" -trimpath -buildvcs=false -ldflags="-s -w -buildid=" -o $out/libexec/wordperch/wordperch-address .
    go list -deps -tags "$tags" -json=ImportPath,Dir,Module,Standard . >packages
    env -u GOARCH go run ./licences <packages >$out/share/wordperch/licences/wordperch-address.txt
    # What the finished program says it contains, against the headings of the licences beside it.
    go version -m $out/libexec/wordperch/wordperch-address | awk '$1 == "dep" { print $2 " " $3 }' >inside
    test -s inside
    while read -r module; do
      grep -qxF "$module" $out/share/wordperch/licences/wordperch-address.txt || { echo "$module has no licence" >&2; exit 1; }
    done <inside
  '';
  # What tests/integration/sitting_machine.py puts in the place of all of them, for a whole machine. It ships nowhere.
  rehearsal = pkgs.runCommand "wordperch-address-rehearsal" { } ''
    ${prepared}
    mkdir -p $out/bin
    go build -tags "$tags" -trimpath -buildvcs=false -o $out/bin/rehearsal ./rehearsal
  '';
  # Tailscale's service, its relay, the certificate authority and the server are stand-ins inside the build.
  tests = pkgs.runCommand "wordperch-address-tests" { } ''
    ${prepared}
    go vet -tags "$tags" ./...
    go test -count=1 -tags "$tags" ./... 2>&1 | tee $out
  '';
}
