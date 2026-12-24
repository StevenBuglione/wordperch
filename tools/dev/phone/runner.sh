#!/usr/bin/env bash
# runner.sh CONSOLE_PORT : one read-only phone on this machine. It ends when its standard input closes or stays silent for 45 seconds.
here=$(cd "$(dirname "$0")" && pwd); port=$1; shift
export ANDROID_HOME=$here/sdk ANDROID_SDK_ROOT=$here/sdk ANDROID_AVD_HOME=$here/avd ANDROID_EMULATOR_HOME=$here/home ANDROID_USER_HOME=$here/home
export ANDROID_TMP=$here/tmp/$port; rm -rf "$here/tmp/$port"; mkdir -p "$ANDROID_TMP"
unset DISPLAY WAYLAND_DISPLAY
[[ -f $here/local.env ]] && . "$here/local.env"
exec 3<&0
nice -n 5 "$here/sdk/emulator/emulator" @Look -ports "$port,$((port + 1))" -read-only -no-window -no-audio -no-boot-anim -no-metrics \
  -snapshot ready -no-snapshot-save -gpu host -feature "GuestAngle,VulkanSnapshots${LOOK_FEATURES:-}" -cores 4 -memory 3072 "$@" 2>&1 3<&- &
phone=$!
( while read -r -t 45 _ <&3; do :; done; kill "$phone" 2>/dev/null; for _ in 1 2 3 4 5 6 7 8; do kill -0 "$phone" 2>/dev/null || exit 0; sleep .5; done; kill -9 "$phone" 2>/dev/null ) &
watcher=$!
exec 3<&-
wait "$phone"; code=$?
kill "$watcher" 2>/dev/null
rm -rf "$here/tmp/$port"
exit $code
