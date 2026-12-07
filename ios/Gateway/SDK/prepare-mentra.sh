#!/bin/sh
set -eu
sdk_dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
checkout="$sdk_dir/MentraBluetoothSDK"
revision=05705aeef089b6b1aa779b9116f6d2ba13b74503
if [ ! -d "$checkout/.git" ]; then
    git clone --quiet --depth 1 --branch 3.4.1 https://github.com/Mentra-Community/mentra-bluetooth-sdk-ios.git "$checkout"
fi
if [ "$(git -C "$checkout" rev-parse HEAD)" != "$revision" ]; then
    printf '%s\n' "Mentra checkout must be at $revision" >&2
    exit 1
fi
if git -C "$checkout" apply --reverse --check "$sdk_dir/perch-display.patch" 2>/dev/null; then
    exit 0
fi
git -C "$checkout" apply "$sdk_dir/perch-display.patch"
