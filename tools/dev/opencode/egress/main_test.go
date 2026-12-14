package main

import (
	"bufio"
	"bytes"
	"encoding/json"
	"io"
	"net"
	"strings"
	"testing"
	"time"
)

func TestDecide(t *testing.T) {
	allow := parseAllow("openrouter.ai, Models.dev ,*.10.0.0.1,**.evil.com,*evil.com,10.0.0.1,localhost")
	if len(allow) != 2 || !allow["openrouter.ai"] || !allow["models.dev"] {
		t.Fatalf("allowlist parsed as %v", allow)
	}
	cases := []struct{ method, target, reason string }{
		{"CONNECT", "openrouter.ai:443", ""},
		{"CONNECT", "OPENROUTER.AI:443", ""},
		{"CONNECT", "models.dev:443", ""},
		{"CONNECT", "openrouter.ai:80", "port"},
		{"CONNECT", "api.openrouter.ai:443", "not-allowed"},
		{"CONNECT", "openrouter.ai.evil.com:443", "not-allowed"},
		{"CONNECT", "example.com:443", "not-allowed"},
		{"CONNECT", "203.0.113.7:443", "not-a-name"},
		{"CONNECT", "[::1]:443", "not-a-name"},
		{"CONNECT", "openrouter.ai", "bad-target"},
		{"GET", "openrouter.ai:443", "not-connect"},
		{"POST", "openrouter.ai", "not-connect"},
	}
	for _, c := range cases {
		if _, _, reason := allow.Decide(c.method, c.target); reason != c.reason {
			t.Errorf("%s %s: got %q, want %q", c.method, c.target, reason, c.reason)
		}
	}
}

func TestSubdomainEntries(t *testing.T) {
	allow := parseAllow("*.anthropic.com,claude.ai")
	if len(allow) != 2 || !allow["*.anthropic.com"] {
		t.Fatalf("allowlist parsed as %v", allow)
	}
	cases := []struct{ target, reason string }{
		{"api.anthropic.com:443", ""},
		{"a.b.anthropic.com:443", ""},
		{"anthropic.com:443", "not-allowed"},
		{"evilanthropic.com:443", "not-allowed"},
		{"anthropic.com.evil.com:443", "not-allowed"},
		{"claude.ai:443", ""},
		{"api.claude.ai:443", "not-allowed"},
		{"api.anthropic.com:80", "port"},
	}
	for _, c := range cases {
		if _, _, reason := allow.Decide("CONNECT", c.target); reason != c.reason {
			t.Errorf("%s: got %q, want %q", c.target, reason, c.reason)
		}
	}
}

func TestOpenKeepsTheOtherRules(t *testing.T) {
	if parseAllow("*")[anyHost] {
		t.Fatal("-allow '*' must not open the proxy; only -open does")
	}
	open := Allowlist{anyHost: true}
	cases := []struct{ method, target, reason string }{
		{"CONNECT", "example.com:443", ""},
		{"CONNECT", "mcp.exa.ai:443", ""},
		{"CONNECT", "example.com:80", "port"},
		{"CONNECT", "203.0.113.7:443", "not-a-name"},
		{"CONNECT", "[2001:db8::1]:443", "not-a-name"},
		{"CONNECT", "localhost:443", "not-a-name"},
		{"CONNECT", "bad_name.example:443", "not-a-name"},
		{"GET", "example.com:80", "not-connect"},
	}
	for _, c := range cases {
		if _, _, reason := open.Decide(c.method, c.target); reason != c.reason {
			t.Errorf("open %s %s: got %q, want %q", c.method, c.target, reason, c.reason)
		}
	}
}

func TestPublic(t *testing.T) {
	for _, ip := range []string{"127.0.0.1", "10.1.2.3", "172.18.0.2", "192.168.1.1", "169.254.1.1", "::1", "fd00::1", "fe80::1", "0.0.0.0"} {
		if public(net.ParseIP(ip)) {
			t.Errorf("%s counted as public", ip)
		}
	}
	for _, ip := range []string{"203.0.113.7", "2001:db8::1"} {
		if !public(net.ParseIP(ip)) {
			t.Errorf("%s counted as private", ip)
		}
	}
}

func TestEmptyAllowlistHasNoNames(t *testing.T) {
	if len(parseAllow("")) != 0 || len(parseAllow(" , ")) != 0 {
		t.Fatal("empty allowlist admitted a name")
	}
}

func TestModeNamesTheRuleThatAdmittedTheHost(t *testing.T) {
	both := parseAllow("api.example.com,*.example.org")
	both[anyHost] = true
	for host, mode := range map[string]string{"api.example.com": "allowlist", "a.example.org": "allowlist", "example.net": "open"} {
		if _, _, reason := both.Decide("CONNECT", host+":443"); reason != "" {
			t.Fatalf("%s refused: %s", host, reason)
		}
		if got := both.Mode(host); got != mode {
			t.Errorf("%s: mode %q, want %q", host, got, mode)
		}
	}
}

// A client that goes away, as a cancelled agent's connection does, closes the upstream connection at once (#159).
func TestAClosedClientClosesTheUpstream(t *testing.T) {
	var log bytes.Buffer
	logMu.Lock()
	out = json.NewEncoder(&log)
	logMu.Unlock()
	client, server := net.Pipe()
	upstream, far := net.Pipe()
	finished := make(chan struct{})
	go func() {
		handle(server, parseAllow("example.com"), func(string) (net.Conn, error) { return upstream, nil })
		close(finished)
	}()
	io.WriteString(client, "CONNECT example.com:443 HTTP/1.1\r\nHost: example.com:443\r\n\r\n")
	status, _ := bufio.NewReader(client).ReadString('\n')
	if !strings.HasPrefix(status, "HTTP/1.1 200") {
		t.Fatalf("status %q", status)
	}
	client.Close()
	closed := make(chan error, 1)
	go func() { _, err := far.Read(make([]byte, 1)); closed <- err }()
	select {
	case err := <-closed:
		if err == nil {
			t.Fatal("upstream still open")
		}
	case <-time.After(2 * time.Second):
		t.Fatal("upstream was not closed after the client went away")
	}
	<-finished
	logMu.Lock()
	text := log.String()
	logMu.Unlock()
	if !strings.Contains(text, `"event":"close"`) || !strings.Contains(text, `"mode":"allowlist"`) || strings.Contains(text, "Host:") {
		t.Fatalf("log %s", text)
	}
}
