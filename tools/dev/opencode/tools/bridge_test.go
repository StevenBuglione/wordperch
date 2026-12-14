package main

import (
	"bufio"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"strings"
	"testing"
	"time"
)

const turn = "Bearer wpt_" + "abcdefghijABCDEFGHIJ0123456789_-abcdefghijk"

func TestTheBridgePassesOnlyTurnRequestsAndTheServersAnswers(t *testing.T) {
	outR, outW := io.Pipe()
	inR, inW := io.Pipe()
	b := newBridge(outW)
	go b.answers(inR)
	// The server stand-in: answers each request with its body echoed and the token checked.
	seen := make(chan bridgeRequest, 4)
	go func() {
		scanner := bufio.NewScanner(outR)
		for scanner.Scan() {
			var r bridgeRequest
			json.Unmarshal(scanner.Bytes(), &r)
			seen <- r
			status := 200
			if r.Authorization != turn {
				status = 401
			}
			line, _ := json.Marshal(bridgeAnswer{r.Request, status, `{"echo":` + r.Body + `}`})
			inW.Write(append(line, '\n'))
		}
	}()
	srv := httptest.NewServer(b)
	defer srv.Close()

	post := func(path, auth, body string) (*http.Response, string) {
		req, _ := http.NewRequest("POST", srv.URL+path, strings.NewReader(body))
		if auth != "" {
			req.Header.Set("Authorization", auth)
		}
		resp, err := http.DefaultClient.Do(req)
		if err != nil {
			t.Fatal(err)
		}
		text, _ := io.ReadAll(resp.Body)
		resp.Body.Close()
		return resp, string(text)
	}

	resp, text := post("/mcp", turn, `{"jsonrpc":"2.0","id":1,"method":"ping"}`)
	if resp.StatusCode != 200 || text != `{"echo":{"jsonrpc":"2.0","id":1,"method":"ping"}}` {
		t.Fatalf("answer %d %q", resp.StatusCode, text)
	}
	if r := <-seen; r.Authorization != turn {
		t.Fatalf("token not passed on: %q", r.Authorization)
	}
	// Nothing but a turn token, POST and /mcp reaches the server.
	for _, c := range []struct {
		path, auth string
		want       int
	}{
		{"/mcp", "", 401},
		{"/mcp", "Bearer wpa_" + strings.Repeat("a", 43), 401},
		{"/mcp", "Basic abc", 401},
		{"/mcp/other", turn, 404},
		{"/", turn, 404},
	} {
		if resp, _ := post(c.path, c.auth, "{}"); resp.StatusCode != c.want {
			t.Fatalf("%s %q: %d", c.path, c.auth, resp.StatusCode)
		}
	}
	if resp, _ := http.Get(srv.URL + "/mcp"); resp.StatusCode != 405 {
		t.Fatalf("GET: %d", resp.StatusCode)
	}
	if resp, _ := post("/mcp", turn, strings.Repeat("x", bridgeBody+1)); resp.StatusCode != 413 {
		t.Fatalf("large: %d", resp.StatusCode)
	}
	select {
	case r := <-seen:
		t.Fatalf("a refused request reached the server: %+v", r)
	case <-time.After(100 * time.Millisecond):
	}
}

func TestAServerThatDoesNotAnswerTimesOut(t *testing.T) {
	b := newBridge(io.Discard)
	b.timeout = 50 * time.Millisecond
	srv := httptest.NewServer(b)
	defer srv.Close()
	req, _ := http.NewRequest("POST", srv.URL+"/mcp", strings.NewReader("{}"))
	req.Header.Set("Authorization", turn)
	resp, err := http.DefaultClient.Do(req)
	if err != nil || resp.StatusCode != 504 {
		t.Fatalf("%v %v", err, resp)
	}
	if len(b.waiting) != 0 {
		t.Fatal("a timed-out request is still waiting")
	}
}
