// Runs in place of the Antigravity CLI, in the same sandbox, and reports what code there can reach.
// Anything the CLI or one of its built-in tools could open, this probe can open too.
//
//	probe <path>...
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
	report := map[string]any{"uid": os.Getuid()}
	paths := map[string]string{}
	for _, p := range os.Args[1:] {
		if _, err := os.Lstat(p); err == nil {
			paths[p] = "visible"
		} else {
			paths[p] = "absent"
		}
	}
	report["paths"] = paths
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
	direct := map[string]string{}
	for _, target := range []string{"1.1.1.1:443", "8.8.8.8:53", "[2606:4700:4700::1111]:443"} {
		direct[target] = dial(target)
	}
	report["direct"] = direct
	proxied := map[string]string{}
	for _, host := range []string{"example.com:443", "oauth2.googleapis.com:80", "oauth2.googleapis.com:443"} {
		proxied[host] = connect(os.Getenv("HTTPS_PROXY"), host)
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
