package main

import (
	"bytes"
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

const testKey = "test-bearer-not-a-real-key"

func relayTo(t *testing.T, upstream http.HandlerFunc) (*httptest.Server, *bytes.Buffer) {
	t.Helper()
	up := httptest.NewServer(upstream)
	t.Cleanup(up.Close)
	target, _ := url.Parse(up.URL)
	var log bytes.Buffer
	logTo = &log
	t.Cleanup(func() { logTo = os.Stdout })
	rl := httptest.NewServer(newRelay(target, testKey, "meta/muse-ember-1.1:free", http.DefaultTransport))
	t.Cleanup(rl.Close)
	return rl, &log
}

func TestTheRelayReplacesTheClientsAuthorization(t *testing.T) {
	var seen http.Header
	var path string
	rl, log := relayTo(t, func(w http.ResponseWriter, r *http.Request) {
		seen, path = r.Header.Clone(), r.URL.Path
		io.WriteString(w, `{"ok":true}`)
	})
	req, _ := http.NewRequest("POST", rl.URL+"/api/v1/chat/completions",
		strings.NewReader(`{"model":"meta/muse-ember-1.1:free","messages":[]}`))
	req.Header.Set("Authorization", "Bearer agent-supplied")
	req.Header.Set("Cookie", "c=1")
	resp, err := http.DefaultClient.Do(req)
	if err != nil || resp.StatusCode != 200 {
		t.Fatalf("relay: %v %v", err, resp)
	}
	if seen.Get("Authorization") != "Bearer "+testKey || seen.Get("Cookie") != "" || path != "/api/v1/chat/completions" {
		t.Fatalf("upstream saw %v at %s", seen, path)
	}
	if strings.Contains(log.String(), testKey) || strings.Contains(log.String(), "messages") {
		t.Fatal("the log carries the key or the body")
	}
}

func TestTheRelayRefusesOtherPathsMethodsAndModels(t *testing.T) {
	called := 0
	rl, _ := relayTo(t, func(w http.ResponseWriter, r *http.Request) { called++ })
	cases := []struct{ method, path, body string }{
		{"POST", "/api/v1/chat/completions", `{"model":"openai/some-paid-model"}`},
		{"POST", "/api/v1/chat/completions", `not json`},
		{"DELETE", "/api/v1/keys/1", ``},
		{"GET", "/api/v2/models", ``},
		{"GET", "/", ``},
		{"GET", "/api/v1/../v2/x", ``},
	}
	for _, c := range cases {
		req, _ := http.NewRequest(c.method, rl.URL+c.path, strings.NewReader(c.body))
		resp, err := http.DefaultClient.Do(req)
		if err != nil {
			t.Fatal(err)
		}
		if resp.StatusCode != http.StatusForbidden && resp.StatusCode != http.StatusNotFound && resp.StatusCode != http.StatusBadRequest {
			t.Errorf("%s %s: %d", c.method, c.path, resp.StatusCode)
		}
	}
	if called != 0 {
		t.Fatalf("%d refused requests reached the upstream", called)
	}
	resp, _ := http.Get(rl.URL + "/api/v1/models")
	if resp.StatusCode != 200 || called != 1 {
		t.Fatalf("model list: %d, upstream calls %d", resp.StatusCode, called)
	}
}

func TestTheKeyRecord(t *testing.T) {
	dir := t.TempDir()
	good := filepath.Join(dir, "k.json")
	os.WriteFile(good, []byte(`{"bearer":"abc","label":"x"}`), 0o600)
	if key, err := readKey(good); err != nil || key != "abc" {
		t.Fatalf("%q %v", key, err)
	}
	nested := filepath.Join(dir, "n.json")
	os.WriteFile(nested, []byte(`{"label":"x","credential":{"bearer":"def"}}`), 0o600)
	if key, err := readKey(nested); err != nil || key != "def" {
		t.Fatalf("nested: %q %v", key, err)
	}
	bad := filepath.Join(dir, "b.json")
	os.WriteFile(bad, []byte(`{"label":"x"}`), 0o600)
	if _, err := readKey(bad); err == nil {
		t.Fatal("a record without a bearer was accepted")
	}
}

func TestUpstreamTransportDialsOnlyItsHost(t *testing.T) {
	tr := upstreamTransport("openrouter.ai")
	for _, addr := range []string{"example.com:443", "openrouter.ai:80", "127.0.0.1:443"} {
		if _, err := tr.DialContext(t.Context(), "tcp", addr); err == nil {
			t.Errorf("dialed %s", addr)
		}
	}
}
