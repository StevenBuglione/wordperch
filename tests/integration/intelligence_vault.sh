#!/usr/bin/env bash
# Requires a built :apps:connector:installDist, JDK 17, D-Bus, libsecret and GNOME Keyring.
# Isolate every path and bus before starting a provider. Never use a real desktop keyring.
set -euo pipefail
cd "$(dirname "$0")/../.."
umask 077
root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
export HOME="$root" XDG_RUNTIME_DIR="$root" XDG_DATA_HOME="$root/data" XDG_CONFIG_HOME="$root/config" XDG_CACHE_HOME="$root/cache"
unset GNOME_KEYRING_CONTROL DBUS_SESSION_BUS_ADDRESS DISPLAY WAYLAND_DISPLAY
export connector="$PWD/apps/connector/build/install/wordperch-connector/bin/wordperch-connector"
test -x "$connector"
if DBUS_SESSION_BUS_ADDRESS="unix:path=$root/absent" "$connector" --check-storage 2>"$root/error"; then
    echo 'Missing Secret Service unexpectedly succeeded.' >&2
    exit 1
fi
grep -q 'Secure storage unavailable' "$root/error"
dbus-run-session -- bash -euc '
    printf "synthetic" | gnome-keyring-daemon --unlock --components=secrets >/dev/null
    printf "fixture" | secret-tool store --label=fixture app wp-test
    "$connector" --check-storage
    test "$(secret-tool lookup app wp-test)" = fixture
    if [[ -n "$(secret-tool search application wordperch-intelligence-v1 2>&1)" ]]; then
        echo "Disposable item still present." >&2
        exit 1
    fi
'
