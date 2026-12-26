# The NixOS machine tests/integration/server_takeover.py takes a household over on.
#
#   nix build --impure --expr 'import ./tests/integration/server_takeover.nix { nixpkgs = <nixpkgs>; key = "ssh-ed25519 ..."; }'
#
# programs.nix-ld gives it the loader that programs from outside Nix look for. docs/v2.0/platform/server-takeover.md
# says what happens without it. `workshop = true` makes the larger one the part `household` builds a release on.
{ nixpkgs, key, workshop ? false }:
(import (nixpkgs + "/nixos/lib/eval-config.nix") {
  system = "x86_64-linux";
  modules = [
    (nixpkgs + "/nixos/modules/virtualisation/qemu-vm.nix")
    ({ pkgs, lib, ... }: {
      system.stateVersion = "26.11";
      networking.hostName = "reading-room";
      networking.firewall.enable = false;
      programs.nix-ld.enable = true;
      services.openssh.enable = true;
      users.users.ada = {
        isNormalUser = true;
        linger = true;
        openssh.authorizedKeys.keys = [ key ];
      };
      users.users.root.openssh.authorizedKeys.keys = [ key ];
      environment.systemPackages = [ pkgs.python3 pkgs.curl ]
        ++ lib.optionals workshop [ pkgs.git pkgs.rsync pkgs.unzip pkgs.which ];
      virtualisation = {
        podman.enable = true;
        graphics = false;
        memorySize = if workshop then 14336 else 4096;
        cores = if workshop then 10 else 4;
        diskSize = if workshop then 49152 else 16384;
      };
    })
  ];
}).config.system.build.vm
