package main

import (
	"bytes"
	"compress/gzip"
	"context"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"sync/atomic"
	"testing"
	"time"
)

const testKey = "test-bearer-not-a-real-key"

func relayTo(t *testing.T, upstream http.HandlerFunc) (*httptest.Server, *bytes.Buffer) {
	rl, _, log := relayWith(t, upstream)
	return rl, log
}

// relayWith also returns the relay, whose record reads retry quickly here.
func relayWith(t *testing.T, upstream http.HandlerFunc) (*httptest.Server, *relay, *bytes.Buffer) {
	t.Helper()
	up := httptest.NewServer(upstream)
	t.Cleanup(up.Close)
	target, _ := url.Parse(up.URL)
	var log bytes.Buffer
	logMu.Lock()
	logTo = &log
	logMu.Unlock()
	handler := newRelay(target, testKey, "meta/muse-ember-1.1:free", http.DefaultTransport)
	handler.records.every, handler.records.limit = 10*time.Millisecond, 300*time.Millisecond
	rl := httptest.NewServer(handler)
	t.Cleanup(func() {
		rl.Close()
		handler.inflight.Wait()
		logMu.Lock()
		logTo = os.Stdout
		logMu.Unlock()
	})
	return rl, handler, &log
}

// lines reads the relay's log so far, one decoded object per line.
func lines(log *bytes.Buffer) []map[string]any {
	logMu.Lock()
	defer logMu.Unlock()
	var out []map[string]any
	for _, line := range strings.Split(strings.TrimSpace(log.String()), "\n") {
		var m map[string]any
		if json.Unmarshal([]byte(line), &m) == nil {
			out = append(out, m)
		}
	}
	return out
}

func find(log *bytes.Buffer, match func(map[string]any) bool, wait time.Duration) map[string]any {
	deadline := time.Now().Add(wait)
	for {
		for _, line := range lines(log) {
			if match(line) {
				return line
			}
		}
		if time.Now().After(deadline) {
			return nil
		}
		time.Sleep(5 * time.Millisecond)
	}
}

func rawLog(log *bytes.Buffer) string {
	logMu.Lock()
	defer logMu.Unlock()
	return log.String()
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
	find(log, func(m map[string]any) bool { return m["path"] == "/api/v1/chat/completions" }, time.Second)
	if strings.Contains(rawLog(log), testKey) || strings.Contains(rawLog(log), "messages") {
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
	if find(log, func(m map[string]any) bool { return m["kept"] == 1.0 && m["listed"] == 3.0 }, time.Second) == nil {
		t.Fatalf("log: %s", rawLog(log))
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
	if find(log, func(m map[string]any) bool {
		return m["model"] == "openai/some-paid-model" && m["path"] == "/api/v1/chat/completions" && m["reason"] == "model"
	}, time.Second) == nil {
		t.Fatalf("a refused model isn't logged by name: %s", rawLog(log))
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

const secret = "Mara left the old iron key"

func completionRequest(t *testing.T, rl *httptest.Server, stream bool) *http.Request {
	t.Helper()
	body := `{"model":"meta/muse-ember-1.1:free","stream":` + map[bool]string{true: "true", false: "false"}[stream] +
		`,"messages":[{"role":"user","content":"` + secret + `"}]}`
	req, _ := http.NewRequest("POST", rl.URL+"/api/v1/chat/completions", strings.NewReader(body))
	req.Header.Set("Accept-Encoding", "gzip, br")
	return req
}

func TestAStreamedAnswerIsMatchedToItsGenerationRecord(t *testing.T) {
	var asked atomic.Int32
	var recordAuth atomic.Value
	stream := ": OPENROUTER PROCESSING\n\n" +
		`data: {"id":"gen-abc123","choices":[{"delta":{"content":"` + secret + `"},"finish_reason":null}]}` + "\n\n" +
		`data: {"id":"gen-abc123","choices":[{"delta":{"content":" with Jory."},"finish_reason":"stop"}]}` + "\n\n" +
		`data: {"id":"gen-abc123","choices":[],"usage":{"prompt_tokens":12,"completion_tokens":5,"total_tokens":17,"cost":0.000021}}` + "\n\n" +
		"data: [DONE]\n\n"
	rl, _, log := relayWith(t, func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/api/v1/chat/completions":
			if r.Header.Get("Accept-Encoding") == "br" {
				t.Error("the agent's encoding reached the upstream")
			}
			w.Header().Set("Content-Type", "text/event-stream")
			io.WriteString(w, stream)
		case "/api/v1/generation":
			recordAuth.Store(r.Header.Get("Authorization"))
			if r.URL.Query().Get("id") != "gen-abc123" || asked.Add(1) < 3 {
				http.NotFound(w, r) // the record lags
				return
			}
			io.WriteString(w, `{"data":{"id":"gen-abc123","model":"meta/muse-ember-1.1-20261201:free","provider_name":"Meta",`+
				`"total_cost":0.000021,"tokens_prompt":12,"tokens_completion":5,"native_tokens_prompt":12,`+
				`"native_tokens_completion":5,"finish_reason":"stop","native_finish_reason":"stop","cancelled":false,`+
				`"streamed":true,"origin":"https://example.invalid/private","app_id":7}}`)
		}
	})
	resp, err := http.DefaultClient.Do(completionRequest(t, rl, true))
	if err != nil {
		t.Fatal(err)
	}
	got, _ := io.ReadAll(resp.Body)
	resp.Body.Close()
	if string(got) != stream {
		t.Fatalf("the agent did not get the stream unchanged:\n%s", got)
	}
	line := find(log, func(m map[string]any) bool { return m["path"] == "/api/v1/chat/completions" }, time.Second)
	if line == nil || line["generation"] != "gen-abc123" || line["outcome"] != "complete" || line["finish"] != "stop" {
		t.Fatalf("request line: %v", line)
	}
	if u, _ := line["usage"].(map[string]any); u["prompt_tokens"] != 12.0 || u["completion_tokens"] != 5.0 || u["cost"] != 0.000021 {
		t.Fatalf("usage: %v", line["usage"])
	}
	rec := find(log, func(m map[string]any) bool { return m["event"] == "record" }, 2*time.Second)
	if rec == nil || rec["found"] != true || rec["attempts"] != 3.0 || rec["cancelled"] != false ||
		rec["total_cost"] != 0.000021 || rec["native_tokens_completion"] != 5.0 || rec["provider_name"] != "Meta" {
		t.Fatalf("record line: %v", rec)
	}
	if _, kept := rec["origin"]; kept {
		t.Fatal("the record line keeps fields a receipt doesn't need")
	}
	if recordAuth.Load() != "Bearer "+testKey {
		t.Fatal("the record was not read with the kept key")
	}
	all := rawLog(log)
	if strings.Contains(all, secret) || strings.Contains(all, "Jory") || strings.Contains(all, testKey) {
		t.Fatalf("the log carries content or the key:\n%s", all)
	}
}

func TestACancelIsLoggedAndClosesTheUpstream(t *testing.T) {
	upstreamClosed := make(chan struct{})
	rl, _, log := relayWith(t, func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/api/v1/chat/completions":
			w.Header().Set("Content-Type", "text/event-stream")
			io.WriteString(w, `data: {"id":"gen-cxl","choices":[{"delta":{"content":"`+secret+`"}}]}`+"\n\n")
			w.(http.Flusher).Flush()
			<-r.Context().Done() // a long answer, until the relay hangs up
			close(upstreamClosed)
		case "/api/v1/generation":
			io.WriteString(w, `{"data":{"id":"gen-cxl","cancelled":true,"finish_reason":null,"native_finish_reason":"cancelled",`+
				`"tokens_prompt":12,"tokens_completion":3,"total_cost":0}}`)
		}
	})
	resp, err := http.DefaultClient.Do(completionRequest(t, rl, true))
	if err != nil {
		t.Fatal(err)
	}
	first := make([]byte, 16)
	if _, err := io.ReadFull(resp.Body, first); err != nil {
		t.Fatal(err)
	}
	resp.Body.Close() // the agent cancels
	select {
	case <-upstreamClosed:
	case <-time.After(2 * time.Second):
		t.Fatal("the upstream request stayed open after the agent hung up")
	}
	line := find(log, func(m map[string]any) bool { return m["path"] == "/api/v1/chat/completions" }, 2*time.Second)
	if line == nil || line["generation"] != "gen-cxl" || line["outcome"] != "client_closed" {
		t.Fatalf("request line: %v", line)
	}
	rec := find(log, func(m map[string]any) bool { return m["event"] == "record" }, 2*time.Second)
	if rec == nil || rec["cancelled"] != true || rec["native_finish_reason"] != "cancelled" {
		t.Fatalf("record line: %v", rec)
	}
}

func TestAPlainAnswerAndAMissingRecord(t *testing.T) {
	rl, _, log := relayWith(t, func(w http.ResponseWriter, r *http.Request) {
		switch r.URL.Path {
		case "/api/v1/chat/completions":
			w.Header().Set("Content-Type", "application/json")
			io.WriteString(w, `{"id":"gen-plain","choices":[{"message":{"content":"`+secret+`"},"finish_reason":"length"}],`+
				`"usage":{"prompt_tokens":9,"completion_tokens":40}}`)
		default:
			http.NotFound(w, r)
		}
	})
	resp, err := http.DefaultClient.Do(completionRequest(t, rl, false))
	if err != nil {
		t.Fatal(err)
	}
	io.Copy(io.Discard, resp.Body)
	resp.Body.Close()
	line := find(log, func(m map[string]any) bool { return m["path"] == "/api/v1/chat/completions" }, time.Second)
	if line == nil || line["generation"] != "gen-plain" || line["outcome"] != "complete" || line["finish"] != "length" {
		t.Fatalf("request line: %v", line)
	}
	rec := find(log, func(m map[string]any) bool { return m["event"] == "record" }, 2*time.Second)
	if rec == nil || rec["found"] != false || rec["status"] != 404.0 {
		t.Fatalf("a record that never appears is logged as not found: %v", rec)
	}
	if strings.Contains(rawLog(log), secret) {
		t.Fatal("the log carries content")
	}
}

func TestOnlyCompletionsAreWatched(t *testing.T) {
	var records atomic.Int32
	rl, _, log := relayWith(t, func(w http.ResponseWriter, r *http.Request) {
		if r.URL.Path == "/api/v1/generation" {
			records.Add(1)
		}
		io.WriteString(w, `{"id":"gen-not-a-completion","data":{}}`)
	})
	resp, _ := http.Get(rl.URL + "/api/v1/key")
	io.Copy(io.Discard, resp.Body)
	resp.Body.Close()
	line := find(log, func(m map[string]any) bool { return m["path"] == "/api/v1/key" }, time.Second)
	if line == nil || line["generation"] != nil || line["outcome"] != nil {
		t.Fatalf("a GET was treated as a completion: %v", line)
	}
	time.Sleep(50 * time.Millisecond)
	if records.Load() != 0 {
		t.Fatal("the relay asked for a record without a completion")
	}
}

func TestTheServersFieldsReplaceTheAgentsInEveryCompletion(t *testing.T) {
	var sent map[string]any
	rl, handler, log := relayWith(t, func(w http.ResponseWriter, r *http.Request) {
		json.NewDecoder(r.Body).Decode(&sent)
		io.WriteString(w, `{"id":"gen-1","choices":[{"finish_reason":"stop"}]}`)
	})
	pinned, err := parsePinned(`{"provider":{"only":["meta"],"allow_fallbacks":false,"max_price":{"prompt":0,"completion":0}},"max_tokens":600}`)
	if err != nil {
		t.Fatal(err)
	}
	handler.pinned = pinned
	body := `{"model":"meta/muse-ember-1.1:free","messages":[{"role":"user","content":"hi"}],"max_tokens":99999,` +
		`"provider":{"allow_fallbacks":true,"only":["someone-paid"]}}`
	resp, err := http.Post(rl.URL+"/api/v1/chat/completions", "application/json", strings.NewReader(body))
	if err != nil || resp.StatusCode != 200 {
		t.Fatalf("relay: %v %v", err, resp)
	}
	provider := sent["provider"].(map[string]any)
	if provider["allow_fallbacks"] != false || provider["only"].([]any)[0] != "meta" || sent["max_tokens"] != float64(600) {
		t.Fatalf("upstream saw %v", sent)
	}
	if sent["messages"] == nil || sent["model"] != "meta/muse-ember-1.1:free" {
		t.Fatalf("the agent's own fields were lost: %v", sent)
	}
	if find(log, func(m map[string]any) bool { return m["pinned"] == true }, time.Second) == nil {
		t.Fatal("the request's line doesn't say its fields were pinned")
	}
	for _, refused := range []string{`[]`, `"x"`, `{"model":"other"}`, `{"messages":[]}`, `{"stream":false}`, `{"models":[]}`} {
		if _, err := parsePinned(refused); err == nil {
			t.Errorf("-body %s was accepted", refused)
		}
	}
}

func TestTheKeyCanArriveOnStandardInput(t *testing.T) {
	key, err := readKeyFrom(strings.NewReader(`{"bearer":"` + testKey + `"}`))
	if err != nil || key != testKey {
		t.Fatalf("%q %v", key, err)
	}
	for _, bad := range []string{``, `nope`, `{"other":1}`, strings.Repeat("x", 70<<10)} {
		if _, err := readKeyFrom(strings.NewReader(bad)); err == nil {
			t.Errorf("accepted %.20q", bad)
		} else if strings.Contains(err.Error(), "x") && len(bad) > 100 {
			t.Error("the error repeats the record")
		}
	}
}

func TestAProxiedRelayReachesOnlyItsUpstreamThroughTheProxy(t *testing.T) {
	proxy, _ := url.Parse("http://10.89.0.2:3128")
	transport := proxiedTransport("openrouter.ai", proxy)
	for _, target := range []string{"https://example.com/api/v1/models", "http://openrouter.ai/api/v1/models", "https://openrouter.ai:8443/x"} {
		req, _ := http.NewRequest("GET", target, nil)
		if _, err := transport.Proxy(req); err == nil {
			t.Errorf("%s would be sent", target)
		}
	}
	req, _ := http.NewRequest("GET", "https://openrouter.ai/api/v1/models", nil)
	if got, err := transport.Proxy(req); err != nil || got.String() != proxy.String() {
		t.Fatalf("upstream not sent through the proxy: %v %v", got, err)
	}
	if _, err := transport.DialContext(context.Background(), "tcp", "openrouter.ai:443"); err == nil {
		t.Fatal("dialled the upstream directly")
	}
	for _, value := range []string{"https://10.0.0.1:3128", "http://user:pw@10.0.0.1:3128", "http://10.0.0.1", "http://10.0.0.1:3128/path"} {
		t.Setenv("HTTPS_PROXY", value)
		if _, err := proxyFromEnvironment(); err == nil {
			t.Errorf("HTTPS_PROXY %s accepted", value)
		}
	}
	t.Setenv("HTTPS_PROXY", "http://10.89.0.2:3128")
	if got, err := proxyFromEnvironment(); err != nil || got.Host != "10.89.0.2:3128" {
		t.Fatalf("%v %v", got, err)
	}
}

func TestAnAgentThatUsesTheRelayAsItsProxyIsServedTheSame(t *testing.T) {
	var path string
	rl, log := relayTo(t, func(w http.ResponseWriter, r *http.Request) {
		path = r.URL.Path
		io.WriteString(w, `{"ok":true}`)
	})
	relayURL, _ := url.Parse(rl.URL)
	client := &http.Client{Transport: &http.Transport{Proxy: http.ProxyURL(relayURL)}}
	// OpenCode's HTTP_PROXY names the relay, so its plain requests to the relay arrive in absolute form.
	resp, err := client.Post("http://"+relayURL.Host+"/api/v1/chat/completions", "application/json",
		strings.NewReader(`{"model":"meta/muse-ember-1.1:free","messages":[]}`))
	if err != nil || resp.StatusCode != 200 || path != "/api/v1/chat/completions" {
		t.Fatalf("absolute form: %v %v %q", err, resp, path)
	}
	if said := rawLog(log); strings.Contains(said, `"host"`) {
		t.Fatalf("the relay's own API is named as another host: %s", said)
	}
	// Anything over https would need CONNECT, which the relay refuses.
	req, _ := http.NewRequest(http.MethodConnect, rl.URL, nil)
	req.Host = "models.dev:443"
	if resp, err := http.DefaultClient.Do(req); err != nil || resp.StatusCode != http.StatusForbidden {
		t.Fatalf("CONNECT: %v %v", err, resp)
	}
	if resp, err := client.Get("http://telemetry.example/v1/events?user=1"); err != nil || resp.StatusCode != http.StatusForbidden {
		t.Fatalf("another host over http: %v %v", err, resp)
	}
	// The log names what the agent tried to reach, and nothing more of it.
	for _, wanted := range []string{"models.dev:443", "telemetry.example"} {
		if find(log, func(m map[string]any) bool { return m["host"] == wanted }, 5*time.Second) == nil {
			t.Errorf("%s isn't in the log: %s", wanted, rawLog(log))
		}
	}
	if said := rawLog(log); strings.Contains(said, "user=1") {
		t.Errorf("the log holds a query: %s", said)
	}
}
