package main

import (
	"net"
	"testing"
)

func TestDecide(t *testing.T) {
	allow := parseAllow("openrouter.ai, Models.dev ,*.evil.com,10.0.0.1,localhost")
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
