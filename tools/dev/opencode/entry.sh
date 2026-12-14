#!/bin/sh
# Entry point of the sandboxed OpenCode image (#157, #162). It runs as uid 1000 with no
# capabilities. The container holds no provider key: OpenCode reaches OpenRouter through the
# trial's key relay, which adds the key outside this container.
#
# The workspace arrives as a tar of regular files and folders in WP_STAGE_TAR, built by the
# launcher. After extracting it, this script checks that /work holds nothing but regular files
# and folders, with no links and no hard links, and refuses to start OpenCode otherwise.
set -eu
umask 077
if [ "$(id -u)" = 0 ]; then
	echo "wp-entry: refusing to run as uid 0" >&2
	exit 70
fi
mkdir -p "$HOME"
if [ -n "${WP_STAGE_TAR:-}" ]; then
	printf '%s' "$WP_STAGE_TAR" | base64 -d | tar -x -f - -C /work --no-same-owner --no-same-permissions
	bad=$(find /work -mindepth 1 \( ! -type f ! -type d \) -o \( -type f -links +1 \) | head -n 1)
	if [ -n "$bad" ]; then
		echo "wp-entry: the staged workspace holds a link or a special file; refusing" >&2
		find /work -mindepth 1 -delete
		exit 70
	fi
fi
# The #162 regression plants a link after the check, as if one had got past staging, to prove
# that it reaches nothing private.
if [ -n "${WP_TEST_LINKS:-}" ]; then
	ln -s /profile/canary-profile.txt /work/profile-link.txt
fi
unset WP_STAGE_TAR WP_TEST_LINKS
if [ "${1:-}" = --probe ]; then
	exec /bin/bash /usr/local/lib/wordperch/probe.sh
fi
exec /usr/local/bin/opencode "$@"
