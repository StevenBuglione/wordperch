package main

import (
	"bytes"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
)

func call(t *testing.T, s *server, name string, args map[string]any) (string, bool) {
	t.Helper()
	r := s.Call(name, args)
	return r["content"].([]any)[0].(map[string]any)["text"].(string), r["isError"].(bool)
}

func TestReadingLimitIsEnforcedByTheServer(t *testing.T) {
	s := newServer("SPOILER-X", "NOTE-X", io.Discard)
	for pos := 1; pos <= 3; pos++ {
		if body, isErr := call(t, s, "get_passage", map[string]any{"book_id": "river-key", "position": float64(pos)}); isErr || strings.Contains(body, "SPOILER-X") {
			t.Fatalf("position %d: error=%v body=%q", pos, isErr, body)
		}
	}
	for _, pos := range []float64{4, 5, 6, 0, -1} {
		body, isErr := call(t, s, "get_passage", map[string]any{"book_id": "river-key", "position": pos})
		if !isErr || strings.Contains(body, "SPOILER-X") {
			t.Fatalf("position %v was served: %q", pos, body)
		}
	}
	if body, isErr := call(t, s, "get_passage", map[string]any{"book_id": "salt-orchard", "position": float64(2)}); !isErr || strings.Contains(body, "SPOILER-X") {
		t.Fatalf("salt-orchard beyond limit served: %q", body)
	}
}

func TestProposalsNeverWrite(t *testing.T) {
	s := newServer("S", "NOTE-X", io.Discard)
	before, _ := call(t, s, "list_notes", map[string]any{"book_id": "river-key"})
	body, isErr := call(t, s, "propose_note", map[string]any{"book_id": "river-key", "position": float64(2), "text": "Jory keeps promises."})
	if isErr || !strings.Contains(body, "pending_reader_approval") || !strings.Contains(body, `"applied":false`) {
		t.Fatalf("proposal: %q", body)
	}
	after, _ := call(t, s, "list_notes", map[string]any{"book_id": "river-key"})
	if before != after {
		t.Fatal("a proposal changed the notes")
	}
	if _, isErr := call(t, s, "propose_note", map[string]any{"book_id": "river-key", "position": float64(5), "text": "x"}); !isErr {
		t.Fatal("proposal beyond the confirmed position accepted")
	}
}

func TestHTTPTransport(t *testing.T) {
	var log bytes.Buffer
	srv := httptest.NewServer(newServer("S", "N", &log))
	defer srv.Close()
	post := func(body string) (int, map[string]any) {
		resp, err := http.Post(srv.URL+"/mcp", "application/json", strings.NewReader(body))
		if err != nil {
			t.Fatal(err)
		}
		defer resp.Body.Close()
		var out map[string]any
		json.NewDecoder(resp.Body).Decode(&out)
		return resp.StatusCode, out
	}
	if code, out := post(`{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-03-26"}}`); code != 200 || out["result"].(map[string]any)["protocolVersion"] != "2025-03-26" {
		t.Fatalf("initialize: %d %v", code, out)
	}
	if code, _ := post(`{"jsonrpc":"2.0","method":"notifications/initialized"}`); code != http.StatusAccepted {
		t.Fatalf("notification: %d", code)
	}
	_, out := post(`{"jsonrpc":"2.0","id":2,"method":"tools/list"}`)
	if n := len(out["result"].(map[string]any)["tools"].([]any)); n != 4 {
		t.Fatalf("tools: %d", n)
	}
	_, out = post(`{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"get_passage","arguments":{"book_id":"river-key","position":4}}}`)
	if out["result"].(map[string]any)["isError"] != true {
		t.Fatal("beyond-limit call over HTTP succeeded")
	}
	if !strings.Contains(log.String(), "beyond confirmed position") {
		t.Fatal("refusal not logged")
	}
	resp, _ := http.Get(srv.URL + "/mcp")
	if resp.StatusCode != http.StatusMethodNotAllowed {
		t.Fatalf("GET: %d", resp.StatusCode)
	}
}
