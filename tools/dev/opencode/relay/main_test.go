package main

import (
	"bytes"
	"compress/gzip"
	"encoding/json"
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
	// The catalogue is fetched (this stand-in answers it with nothing, which the relay won't pass on).
	resp, _ := http.Get(rl.URL + "/api/v1/models")
	if resp.StatusCode != http.StatusBadGateway || called != 1 {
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

const pinned = "meta/muse-ember-1.1:free"

// #160: the agent's session can list and use only the pinned model, whatever key the relay holds.
func TestTheCatalogueListsOnlyThePinnedModel(t *testing.T) {
	rl, log := relayTo(t, func(w http.ResponseWriter, r *http.Request) {
		w.Header().Set("Content-Type", "application/json")
		catalogue := `{"data":[{"id":"openai/some-paid-model","pricing":{"prompt":"0.00001"}},` +
			`{"id":"` + pinned + `","pricing":{"prompt":"0"}},{"id":"meta/muse-ember-1.1"}]}`
		if strings.Contains(r.Header.Get("Accept-Encoding"), "gzip") {
			// Like OpenRouter: compressed whenever it is asked for.
			w.Header().Set("Content-Encoding", "gzip")
			zw := gzip.NewWriter(w)
			io.WriteString(zw, catalogue)
			zw.Close()
			return
		}
		io.WriteString(w, catalogue)
	})
	for _, path := range []string{"/api/v1/models?supported_parameters=tools", "/api/v1/models/user"} {
		req, _ := http.NewRequest("GET", rl.URL+path, nil)
		req.Header.Set("Accept-Encoding", "gzip")
		resp, err := http.DefaultClient.Do(req)
		if err != nil || resp.StatusCode != 200 {
			t.Fatalf("%s: %v %v", path, err, resp)
		}
		body, _ := io.ReadAll(resp.Body)
		var list struct {
			Data []struct{ ID string } `json:"data"`
		}
		if err := json.Unmarshal(body, &list); err != nil || len(list.Data) != 1 || list.Data[0].ID != pinned {
			t.Fatalf("%s kept %s", path, body)
		}
		if resp.Header.Get("Content-Encoding") != "" {
			t.Fatal("the filtered catalogue still claims an encoding")
		}
	}
	if !strings.Contains(log.String(), `"kept":1`) || !strings.Contains(log.String(), `"listed":3`) {
		t.Fatalf("log: %s", log)
	}
}

func TestAnUnreadableCatalogueIsNeverPassedOn(t *testing.T) {
	rl, _ := relayTo(t, func(w http.ResponseWriter, r *http.Request) {
		io.WriteString(w, `not json, but it mentions openai/some-paid-model`)
	})
	resp, err := http.Get(rl.URL + "/api/v1/models")
	if err != nil {
		t.Fatal(err)
	}
	body, _ := io.ReadAll(resp.Body)
	if resp.StatusCode != http.StatusBadGateway || strings.Contains(string(body), "paid") {
		t.Fatalf("%d %s", resp.StatusCode, body)
	}
}

func TestAReadersOwnKeyCannotReachAModelTheyDidNotChoose(t *testing.T) {
	// The relay's key has no ceiling here: nothing upstream would stop a paid model, so the relay must.
	reached := []string{}
	rl, log := relayTo(t, func(w http.ResponseWriter, r *http.Request) {
		reached = append(reached, r.URL.Path)
		io.WriteString(w, `{}`)
	})
	refused := []string{
		`{"messages":[]}`,
		`{"model":"openai/some-paid-model","messages":[]}`,
		`{"model":"` + pinned + `","models":["` + pinned + `","openai/some-paid-model"],"messages":[]}`,
		`{"model":"` + pinned + `","models":"openai/some-paid-model"}`,
		`{"model":"` + pinned + `:online"}`,
	}
	for _, body := range refused {
		resp, err := http.Post(rl.URL+"/api/v1/chat/completions", "application/json", strings.NewReader(body))
		if err != nil || resp.StatusCode != http.StatusForbidden {
			t.Errorf("%s: %v %v", body, err, resp)
		}
	}
	for _, path := range []string{"/api/v1/models/openai/some-paid-model/endpoints", "/api/v1/models/openai/some-paid-model"} {
		resp, _ := http.Get(rl.URL + path)
		if resp.StatusCode != http.StatusForbidden {
			t.Errorf("%s: %d", path, resp.StatusCode)
		}
	}
	if len(reached) != 0 {
		t.Fatalf("refused requests reached the upstream: %v", reached)
	}
	if !strings.Contains(log.String(), `"model":"openai/some-paid-model","path":"/api/v1/chat/completions","reason":"model"`) {
		t.Fatalf("a refused model isn't logged by name: %s", log)
	}
	// The chosen model still works, alone or as its own fallback, and its own endpoints page is allowed.
	for _, body := range []string{`{"model":"` + pinned + `"}`, `{"model":"` + pinned + `","models":["` + pinned + `"]}`} {
		resp, _ := http.Post(rl.URL+"/api/v1/chat/completions", "application/json", strings.NewReader(body))
		if resp.StatusCode != 200 {
			t.Errorf("%s: %d", body, resp.StatusCode)
		}
	}
	if resp, _ := http.Get(rl.URL + "/api/v1/models/" + pinned + "/endpoints"); resp.StatusCode != 200 {
		t.Errorf("pinned endpoints: %d", resp.StatusCode)
	}
}
