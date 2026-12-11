# Python with Playwright, numpy, Pillow and scikit-image for tools/design/parity.py:
#   nix-shell tools/design/parity.nix --run "python3 tools/design/parity.py compare"
let pkgs = import <nixpkgs> {}; in pkgs.mkShell {
  packages = [ (pkgs.python3.withPackages (ps: [ ps.playwright ps.numpy ps.pillow ps.scikit-image ])) ];
  PLAYWRIGHT_BROWSERS_PATH = "${pkgs.playwright-driver.browsers}";
  PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS = "true";
}
