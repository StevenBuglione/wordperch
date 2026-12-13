#!/usr/bin/env bash
# Opens the WordPerch Playground: every real screen, in a phone, phone-landscape, tablet, TV or web frame, against
# the fixture or the private preview server (--kavita), live-reloaded after each saved edit to ui/kit or
# ui/screens. Pick the device and screen in the window's sidebar, or write them to ui/catalog/build/playground.go
# ("device=TV" and "screen=Focus" lines) to switch it from a script. See docs/tv-redesign/premium-reader.md.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# Xwayland's :0 socket link has been seen to vanish while Xwayland keeps running on its X0_ twin; without it no
# Java window can open. Put the link back when that is the case.
if [[ "${DISPLAY:-}" == ":0" && ! -e /tmp/.X11-unix/X0 && -S /tmp/.X11-unix/X0_ ]]; then
  ln -s X0_ /tmp/.X11-unix/X0 && echo "Restored the missing /tmp/.X11-unix/X0 link."
fi
# --auto: a second Gradle daemon recompiles and reloads on every save. Without it, run `tools/dev/gradlew reload`.
playground=("$root/tools/dev/gradlew" :ui:catalog:hotRunDesktop --mainClass wordperch.ui.catalog.PlaygroundKt --auto)
if [[ "${1:-}" != "--kavita" ]]; then
  exec "${playground[@]}" "$@"
fi
shift
# Keep a separately launched preview alive. Otherwise own just the process started here.
sessions="$root/.dev-stack-playground/sessions.json"
if [[ -s "$sessions" ]] && curl --silent --fail --max-time 2 --output /dev/null http://127.0.0.1:18792/api/v2/setup/status; then
  exec "${playground[@]}" "$@"
fi
"$root/tools/dev/gradlew" :services:server:installPlayground :apps:web-kmp:verifyWebDistribution
nix shell nixpkgs#jdk17 -c python3 -I "$root/tools/dev/playground-library.py" &
private_preview_pid=$!
stop_owned_preview() {
  kill -TERM "$private_preview_pid" 2>/dev/null || true
  wait "$private_preview_pid" 2>/dev/null || true
}
trap stop_owned_preview EXIT
# The sample is available immediately. The sidebar switches once the library is ready.
"${playground[@]}" "$@"
