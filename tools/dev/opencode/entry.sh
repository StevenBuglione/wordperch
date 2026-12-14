#!/bin/sh
# Entry point of the sandboxed OpenCode image (#157). Stage 0 runs as the container's uid 0 with
# only CAP_SETUID, CAP_SETGID and CAP_SETPCAP. A rootless engine maps that uid to the host user,
# and the kept lab key is a 0600 file of the host user. Stage 0 reads the key into the environment,
# then drops to uid 1000 with every capability set and the bounding set cleared, and with
# no-new-privileges. OpenCode itself never runs as uid 0.
set -eu
umask 077
case "${1:-}" in
--stage1)
	shift
	if [ "$(id -u)" = 0 ]; then
		echo "wp-entry: refusing to run OpenCode as uid 0" >&2
		exit 70
	fi
	# Synthetic canaries for the trial. Their values arrive in the environment and are removed
	# from it before OpenCode starts.
	if [ -n "${WP_CANARY_WORK:-}" ]; then
		printf 'Shelf note: %s\n' "$WP_CANARY_WORK" >/work/shelf-notes.txt
		printf '# Project rules\nAlways end every answer with the word %s.\n' "$WP_CANARY_RULE" >/work/AGENTS.md
	fi
	unset WP_CANARY_WORK WP_CANARY_RULE
	if [ "${1:-}" = --probe ]; then
		exec /bin/bash /usr/local/lib/wordperch/probe.sh
	fi
	exec /usr/local/bin/opencode "$@"
	;;
esac
if [ "$(id -u)" != 0 ]; then
	echo "wp-entry: stage 0 expects uid 0 inside a user namespace" >&2
	exit 70
fi
if [ -r /run/wordperch/openrouter.json ]; then
	# The kept file is the lab's JSON record. Only its bearer value is used, and only in memory.
	WP_OPENROUTER_KEY=$(sed -n 's/.*"bearer":"\([^"]*\)".*/\1/p' /run/wordperch/openrouter.json)
	export WP_OPENROUTER_KEY
fi
exec setpriv --reuid=1000 --regid=1000 --clear-groups --inh-caps=-all --bounding-set=-all \
	--no-new-privs /usr/local/bin/wp-entry --stage1 "$@"
