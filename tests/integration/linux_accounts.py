"""Exercise fresh desktop processes on an isolated Secret Service with no personal credentials."""
import os
from pathlib import Path
import secrets
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.path.insert(0, str(Path(__file__).resolve().parent))
from intelligence_demo import ROOT, binary


def main():
    with TemporaryDirectory() as folder:
        root = Path(folder)
        connector = binary(root, "apps/connector", "wordperch-connector")
        build = ROOT / "apps/connector/build/classes/kotlin"
        assert (build / "lab/wordperch/connector/AccountRecoveryLab.class").is_file(), "Build :apps:connector:labClasses"
        cp = os.pathsep.join((str(build / "lab"), str(build / "test"), str(Path(connector).parents[1] / "lib/*")))
        # Build the environment from scratch. Never inherit the desktop bus, keyring
        # socket, config or data paths. The test daemon owns a new temporary login.
        env = dict(PATH=os.environ["PATH"], LANG="C.UTF-8", HOME=folder, TMPDIR=folder)
        for name in ("runtime", "data", "cache", "config"):
            (root / name).mkdir(mode=0o700)
            env["XDG_" + name.upper() + ("_DIR" if name == "runtime" else "_HOME")] = str(root / name)
        subprocess.run(["dbus-run-session", "--", "sh", "-ec", """
            umask 077
            exec 3<&0
            gnome-keyring-daemon --foreground --unlock --components=secrets <&3 >/dev/null &
            daemon=$!
            exec 3<&-
            trap 'kill "$daemon" 2>/dev/null || true; wait "$daemon" || true' EXIT
            for attempt in $(seq 1 50); do
                kill -0 "$daemon" || exit 1
                if dbus-send --session --print-reply --dest=org.freedesktop.DBus /org/freedesktop/DBus \\
                  org.freedesktop.DBus.NameHasOwner string:org.freedesktop.secrets | grep -q 'boolean true'; then
                    # Inspect only the object paths in this fresh collection, never secret values.
                    empty_collection() {
                        items=$(dbus-send --session --print-reply --dest=org.freedesktop.secrets \\
                            /org/freedesktop/secrets/collection/login org.freedesktop.DBus.Properties.Get \\
                            string:org.freedesktop.Secret.Collection string:Items)
                        echo "$items" | grep -q 'array'
                        if echo "$items" | grep -q 'object path'; then
                            echo "Unexpected item in temporary collection" >&2
                            exit 1
                        fi
                    }
                    empty_collection
                    for phase in choose remove review verify; do
                        java -cp "$1" wordperch.connector.AccountRecoveryLab "$phase"
                        echo "Passed $phase in a fresh desktop process"
                    done
                    empty_collection
                    echo "Verified empty temporary collection"
                    exit 0
                fi
                sleep .1
            done
            exit 1
        """, "account-recovery", cp], env=env, check=True, timeout=90, input=secrets.token_hex().encode())


if __name__ == "__main__":
    main()
