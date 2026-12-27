# A throwaway virtual machine for the live-chat lab's rehearsal, for a builder without rootless Podman (#227).
# It needs no root and no KVM, has no way out to the internet, and turns itself off when the rehearsal ends.
#
#     nix build --impure --out-link chat-lab-vm --expr \
#       'import ./tools/dev/chat_lab_vm.nix { checkout = toString ./.; }'
#     NIX_DISK_IMAGE=$(mktemp -u) chat-lab-vm/bin/run-chat-lab-vm
#
# First build the server (tools/dev/intelligence-lab chat build) and make the folder lab-out/old: the files wordperch and
# wordperch-content-helper built from the revision OLD_REVISION in chat_lab.py, and that revision's plugins/shelf as
# shelf, with files in place of its links. The rehearsal sets the lab up with those. The results go to lab-out.
# With lab = "notes" it rehearses the notes trial (notes_lab.py) instead, which needs only the server and an empty lab-out.
# With lab = "round" it rehearses the round (round_lab.py), which needs the same.
{ checkout, programs ? "", lab ? "chat" }:
let
  lock = builtins.fromJSON (builtins.readFile ../../flake.lock);
  nixpkgs = builtins.fetchTree lock.nodes.${lock.nodes.${lock.root}.inputs.nixpkgs}.locked;
in
(import "${nixpkgs}/nixos/lib/eval-config.nix" {
  system = builtins.currentSystem;
  modules = [
    ({ modulesPath, pkgs, ... }:
    let carry = name: pkgs.writeShellScript "carry-${name}"; in {
      imports = [ "${modulesPath}/virtualisation/qemu-vm.nix" ];
      networking.hostName = "chat-lab";
      system.stateVersion = "26.11";
      documentation.enable = false;
      virtualisation = {
        cores = 8;
        memorySize = 8192;
        diskSize = 16384;
        graphics = false;
        restrictNetwork = true;
        podman.enable = true;
        sharedDirectories.checkout = { source = checkout; target = "/checkout"; };
        sharedDirectories.out = { source = "${checkout}/lab-out"; target = "/out"; writable = true; };
      };
      users.users.lab = { isNormalUser = true; uid = 1000; linger = true; };
      systemd.settings.Manager.DefaultTimeoutStartSec = "600s";
      systemd.services.rehearsal = {
        wantedBy = [ "multi-user.target" ];
        after = [ "user@1000.service" ];
        requires = [ "user@1000.service" ];
        path = [ pkgs.bash pkgs.coreutils pkgs.go pkgs.podman pkgs.python3 pkgs.systemd ];
        environment = {
          XDG_RUNTIME_DIR = "/run/user/1000";
          HOME = "/home/lab";
          GOCACHE = "/home/lab/go";
          GOFLAGS = "-buildvcs=false";
          PYTHONUNBUFFERED = "1";
        };
        serviceConfig = {
          User = "lab";
          WorkingDirectory = "/checkout";
          StandardOutput = "journal+console";
          StandardError = "journal+console";
          ExecStart = "${pkgs.python3}/bin/python3 -I tools/dev/${lab}_lab.py rehearse ${programs} --out /home/lab/results${if lab == "chat" then " --old /home/lab/old" else ""}";
          # The guest's root carries files in and out. Some hosts let only their own user write there, so `lab` is tried next.
          ExecStartPre = "+${carry "in" ''
            if [ -d /out/old ]; then cp -r /out/old /home/lab/old; chown -R lab /home/lab/old; fi
            if [ -d /out/go ]; then cp -r /out/go /home/lab/go; chown -R lab /home/lab/go; fi
          ''}";
          ExecStopPost = "+${carry "out" ''
            journalctl -b --no-pager > /home/lab/journal.log
            chown -R lab /home/lab/results /home/lab/journal.log || true
            for one in results journal.log; do
              cp -r /home/lab/$one /out/ || ${pkgs.util-linux}/bin/runuser -u lab -- cp -r /home/lab/$one /out/ || true
            done
            systemctl poweroff --no-block
          ''}";
        };
      };
    })
  ];
}).config.system.build.vm
