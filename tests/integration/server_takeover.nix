# The NixOS machine tests/integration/server_takeover.py takes a household over on.
#
#   nix build --impure --expr 'import ./tests/integration/server_takeover.nix { nixpkgs = <nixpkgs>; key = "ssh-ed25519 ..."; }'
#
# programs.nix-ld gives it the loader that programs from outside Nix look for. docs/v2.0/platform/server-takeover.md
# says what happens without it.
{ nixpkgs, key }:
(import (nixpkgs + "/nixos/lib/eval-config.nix") {
  system = "x86_64-linux";
  modules = [
    (nixpkgs + "/nixos/modules/virtualisation/qemu-vm.nix")
    ({ pkgs, ... }: {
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
      environment.systemPackages = [ pkgs.python3 pkgs.curl ];
      virtualisation = {
        podman.enable = true;
        graphics = false;
        memorySize = 4096;
        cores = 4;
        diskSize = 16384;
      };
    })
  ];
}).config.system.build.vm
