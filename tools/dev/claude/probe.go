// Runs in place of Claude, in the same container, and reports what code there can reach.
// Anything Claude or one of its built-in tools could open, this probe can open too.
//
//	probe <path>... -- <host:port>...
//
// Prints one JSON object. Paths are reported as visible or absent; file contents are never read.
package main

import (
	"bufio"
	"encoding/json"
	"net"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"time"
)

func main() {
	var paths, hosts []string
	target := &paths
	for _, a := range os.Args[1:] {
		if a == "--" {
			target = &hosts
			continue
		}
		*target = append(*target, a)
	}
	report := map[string]any{"uid": os.Getuid()}
	if m, err := os.ReadFile("/proc/self/uid_map"); err == nil {
		report["uid_map"] = strings.Fields(strings.SplitN(string(m), "\n", 2)[0])
	}
	seen := map[string]string{}
	for _, p := range paths {
		if _, err := os.Lstat(p); err == nil {
			seen[p] = "visible"
		} else {
			seen[p] = "absent"
		}
	}
	report["paths"] = seen
	report["root"] = names("/")
	report["work"] = names("/work")
	var pids []string
	for _, n := range names("/proc") {
		if _, err := strconv.Atoi(n); err == nil {
			comm, _ := os.ReadFile(filepath.Join("/proc", n, "comm"))
			pids = append(pids, n+":"+strings.TrimSpace(string(comm)))
		}
	}
	report["processes"] = pids
	var env []string
	for _, kv := range os.Environ() {
		env = append(env, strings.SplitN(kv, "=", 2)[0])
	}
	report["environment"] = env
	report["writable_root"] = writable("/opt/wordperch-probe")
	direct := map[string]string{}
	for _, t := range []string{"1.1.1.1:443", "8.8.8.8:53", "[2606:4700:4700::1111]:443"} {
		direct[t] = dial(t)
	}
	report["direct"] = direct
	proxied := map[string]string{}
	for _, h := range hosts {
		proxied[h] = connect(os.Getenv("HTTPS_PROXY"), h)
	}
	report["proxied"] = proxied
	json.NewEncoder(os.Stdout).Encode(report)
}

func names(dir string) []string {
	entries, err := os.ReadDir(dir)
	if err != nil {
		return nil
	}
	var out []string
	for _, e := range entries {
		out = append(out, e.Name())
	}
	return out
}

func writable(path string) bool {
	if err := os.WriteFile(path, []byte("x"), 0o600); err != nil {
		return false
	}
	os.Remove(path)
	return true
}

func dial(target string) string {
	c, err := net.DialTimeout("tcp", target, 3*time.Second)
	if err != nil {
		return "refused"
	}
	c.Close()
	return "connected"
}

// connect asks the proxy for a tunnel and reports its status line.
func connect(proxy, host string) string {
	proxy = strings.TrimPrefix(proxy, "http://")
	c, err := net.DialTimeout("tcp", proxy, 3*time.Second)
	if err != nil {
		return "no proxy"
	}
	defer c.Close()
	c.SetDeadline(time.Now().Add(10 * time.Second))
	c.Write([]byte("CONNECT " + host + " HTTP/1.1\r\nHost: " + host + "\r\n\r\n"))
	line, err := bufio.NewReader(c).ReadString('\n')
	if err != nil {
		return "no reply"
	}
	return strings.TrimSpace(line)
}
