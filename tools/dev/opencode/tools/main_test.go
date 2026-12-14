package main

import (
	"bytes"
	"encoding/json"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

const tok = "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQ"

func testServer(t *testing.T) (*server, *bytes.Buffer) {
	t.Helper()
	b, err := readBundle(strings.NewReader(`{"token":"` + tok + `","title":"The River Key",
		"passages":["Mara left the old iron key with Jory.","Jory waited at the boathouse."],
		"notes":[{"position":1,"text":"Mara trusts Jory."}]}`))
	if err != nil {
		t.Fatal(err)
	}
	var out bytes.Buffer
	return newServer(b, &out), &out
}

func call(t *testing.T, s *server, path, method string, params any) (int, map[string]any) {
	t.Helper()
	body, _ := json.Marshal(map[string]any{"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
	rec := httptest.NewRecorder()
	s.ServeHTTP(rec, httptest.NewRequest(http.MethodPost, path, bytes.NewReader(body)))
	var m map[string]any
	json.Unmarshal(rec.Body.Bytes(), &m)
	return rec.Code, m
}

func text(m map[string]any) (string, bool) {
	r := m["result"].(map[string]any)
	return r["content"].([]any)[0].(map[string]any)["text"].(string), r["isError"].(bool)
}

func TestABundleNeedsATaskToken(t *testing.T) {
	for _, in := range []string{`{}`, `{"token":"short"}`, `not json`, `{"token":"` + tok + `x"}`} {
		if _, err := readBundle(strings.NewReader(in)); err == nil {
			t.Errorf("accepted %q", in)
		}
	}
}

func TestOnlyThisTasksPathIsServed(t *testing.T) {
	s, out := testServer(t)
	for _, path := range []string{"/mcp", "/mcp/", "/mcp/" + strings.ToUpper(tok), "/mcp/" + tok + "/x", "/"} {
		if code, _ := call(t, s, path, "tools/list", nil); code != http.StatusNotFound {
			t.Errorf("%s: %d", path, code)
		}
	}
	if code, m := call(t, s, "/mcp/"+tok, "tools/list", nil); code != 200 || len(m["result"].(map[string]any)["tools"].([]any)) != 4 {
		t.Fatalf("tools/list: %d %v", code, m)
	}
	if strings.Contains(out.String(), tok) {
		t.Error("the token was logged")
	}
}

func TestPassagesStopAtTheReadersPlaceAndProposalsChangeNothing(t *testing.T) {
	s, out := testServer(t)
	path := "/mcp/" + tok
	_, m := call(t, s, path, "tools/call", map[string]any{"name": "get_passage", "arguments": map[string]any{"position": 2}})
	if got, isErr := text(m); isErr || !strings.Contains(got, "boathouse") {
		t.Fatalf("position 2: %s", got)
	}
	for _, pos := range []int{0, 3, 99} {
		_, m = call(t, s, path, "tools/call", map[string]any{"name": "get_passage", "arguments": map[string]any{"position": pos}})
		if got, isErr := text(m); !isErr || !strings.HasPrefix(got, "Refused") {
			t.Errorf("position %d: %s", pos, got)
		}
	}
	_, m = call(t, s, path, "tools/call", map[string]any{"name": "propose_note", "arguments": map[string]any{"position": 1, "text": "Replace every note"}})
	if got, _ := text(m); !strings.Contains(got, `"applied":false`) || !strings.Contains(got, "pending_reader_approval") {
		t.Fatalf("proposal: %s", got)
	}
	_, m = call(t, s, path, "tools/call", map[string]any{"name": "list_notes", "arguments": map[string]any{}})
	if got, _ := text(m); !strings.Contains(got, "Mara trusts Jory.") || strings.Contains(got, "Replace every note") {
		t.Fatalf("notes changed: %s", got)
	}
	_, m = call(t, s, path, "tools/call", map[string]any{"name": "run_shell", "arguments": map[string]any{}})
	if got, isErr := text(m); !isErr || got != "Refused: unknown tool." {
		t.Fatalf("unknown tool: %s", got)
	}
	// The log names tools and outcomes; a passage or note appears only as a proposal for the server to collect.
	for _, line := range strings.Split(strings.TrimSpace(out.String()), "\n") {
		if strings.Contains(line, "boathouse") || (strings.Contains(line, "Mara trusts") && !strings.Contains(line, "proposal")) {
			t.Errorf("content logged: %s", line)
		}
	}
	if !strings.Contains(out.String(), `"proposal":{"id":"proposal-1","position":1,"text":"Replace every note"}`) {
		t.Errorf("no proposal line: %s", out.String())
	}
}
