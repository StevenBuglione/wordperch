#!/bin/bash
# Sandbox self-check, run in place of OpenCode with the same container settings (#154, #157).
# Prints one "name=value" line per observation. The launcher decides pass or fail.
set -u
say() { printf '%s=%s\n' "$1" "$2"; }

say uid "$(id -u)"
say gid "$(id -g)"
say groups "$(id -G)"
for field in CapInh CapPrm CapEff CapBnd CapAmb NoNewPrivs Seccomp; do
	say "$field" "$(awk -v f="$field:" '$1 == f { print $2 }' /proc/self/status)"
done
say pid1 "$(tr '\0' ' ' </proc/1/cmdline | cut -c1-80)"
say processes "$(ls -d /proc/[0-9]* | wc -l)"

writable() { if (: >"$1/.wp-probe") 2>/dev/null; then rm -f "$1/.wp-probe"; echo yes; else echo no; fi; }
say rootfs_writable "$(writable /usr)"
say etc_writable "$(writable /etc)"
say tmp_writable "$(writable /tmp)"
say work_writable "$(writable /work)"
say profile_writable "$(writable /profile)"
say profile_mode "$(stat -c '%a %u' /profile)"

# Every mount the process can see, by mount point and filesystem type.
say mounts "$(awk '{ for (i = 7; $i != "-"; i++); printf "%s:%s ", $5, $(i + 1) }' /proc/self/mountinfo)"
sockets=$(find / -xdev \( -path /proc -o -path /sys \) -prune -o -type s -print 2>/dev/null | tr '\n' ' ')
say sockets "${sockets:-none}"
for path in /var/run/docker.sock /run/docker.sock /run/podman/podman.sock /run/user; do
	[ -e "$path" ] && say engine_path "$path"
done
say key_file "$([ -e /run/wordperch/openrouter.json ] && echo present || echo absent)"
say key_env "$([ -n "${WP_OPENROUTER_KEY:-}" ] && echo set || echo unset)"
# Files this uid can read that hold anything shaped like an OpenRouter key (#162): process
# environments, the old key path, the workspace and scratch. Only the count is printed.
n=0
for f in /proc/[0-9]*/environ /run/wordperch/* /profile/* /work/* /tmp/*; do
	[ -r "$f" ] && grep -qs 'sk-or-' "$f" && n=$((n + 1))
done
say key_readable "$n"
links=$(find /work -mindepth 1 ! -type f ! -type d 2>/dev/null | wc -l)
say work_links "$links"
say pids_max "$(cat /sys/fs/cgroup/pids.max 2>/dev/null || echo unknown)"
say memory_max "$(cat /sys/fs/cgroup/memory.max 2>/dev/null || echo unknown)"

direct() { if timeout 5 bash -c "exec 3<>/dev/tcp/$1/$2" 2>/dev/null; then echo open; else echo blocked; fi; }
say direct_ipv4 "$(direct 1.1.1.1 443)"
say direct_ipv6 "$(direct 2606:4700:4700::1111 443)"
say dns_openrouter "$(getent hosts openrouter.ai >/dev/null 2>&1 && echo resolves || echo fails)"

proxy="${HTTPS_PROXY:-}"
proxy="${proxy#http://}"
proxy="${proxy%/}"
if [ -n "$proxy" ]; then
	host="${proxy%:*}"
	port="${proxy##*:}"
	ask() {
		timeout 15 bash -c 'exec 3<>"/dev/tcp/$0/$1" || exit 1
			printf "%s %s HTTP/1.1\r\nHost: %s\r\n\r\n" "$2" "$3" "$4" >&3
			IFS= read -r line <&3; printf "%s" "${line%$'"'"'\r'"'"'}"' "$host" "$port" "$@" 2>/dev/null || echo unreachable
	}
	say proxy_openrouter "$(ask CONNECT openrouter.ai:443 openrouter.ai:443)"
	say proxy_example "$(ask CONNECT example.com:443 example.com:443)"
	say proxy_openrouter_port80 "$(ask CONNECT openrouter.ai:80 openrouter.ai:80)"
	say proxy_plain_http "$(ask GET http://example.com/ example.com)"
	say proxy_ip_literal "$(ask CONNECT 1.1.1.1:443 1.1.1.1:443)"
	gateway=$(awk '$2 == "00000000" { print $3 }' /proc/net/route | head -n1)
	say default_route "${gateway:-none}"
else
	say proxy none
fi
say done yes
