#!/usr/bin/env bash
# Opens the WordPerch Playground: every real screen, in a phone, phone-landscape, tablet, TV or web frame, against
# the sample library (design/fixtures/sample.json), live-reloaded within seconds of each saved edit to ui/kit or
# ui/screens. Pick the device and screen in the window's sidebar, or write them to ui/catalog/build/playground.go
# ("device=TV" and "screen=Focus" lines) to switch it from a script. See docs/tv-redesign/ux-lockdown-handoff.md.
set -euo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
# Xwayland's :0 socket link has been seen to vanish while Xwayland keeps running on its X0_ twin; without it no
# Java window can open. Put the link back when that is the case.
if [[ "${DISPLAY:-}" == ":0" && ! -e /tmp/.X11-unix/X0 && -S /tmp/.X11-unix/X0_ ]]; then
  ln -s X0_ /tmp/.X11-unix/X0 && echo "Restored the missing /tmp/.X11-unix/X0 link."
fi
# --auto: a second Gradle daemon recompiles and reloads on every save. Without it, run `tools/dev/gradlew reload`.
exec "$root/tools/dev/gradlew" :ui:catalog:hotRunDesktop --mainClass wordperch.ui.catalog.PlaygroundKt --auto "$@"
