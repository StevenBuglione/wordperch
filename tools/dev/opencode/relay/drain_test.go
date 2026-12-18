package main

import (
	"bufio"
	"bytes"
	"encoding/json"
	"io"
	"net"
	"net/http"
	"os"
	"os/exec"
	"strings"
	"sync"
	"syscall"
	"testing"
	"time"
)

// served runs the relay as main does, on its own http.Server, so it can be drained. Lookups of a lagging record
// would wait an hour between attempts. Each request's line is held back until release.
func served(t *testing.T, upstream http.HandlerFunc) (string, *relay, *http.Server, *bytes.Buffer, chan struct{}, func()) {
	t.Helper()
	reached, release := holdLines(t)
	_, handler, log := relayWith(t, upstream)
	handler.records.every = time.Hour
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	server := &http.Server{Handler: handler}
	go server.Serve(listener)
	t.Cleanup(func() { release(); server.Close() })
	return "http://" + listener.Addr().String(), handler, server, log, reached, release
}

// events are the relay's lines so far, each as its "event" or its "path", in order.
func events(log *bytes.Buffer) []string {
	var out []string
	for _, m := range lines(log) {
		if event, ok := m["event"].(string); ok {
			out = append(out, event)
		} else {
			out = append(out, m["path"].(string))
		}
	}
	return out
}

// holdLines keeps each request's line back until release is called.
func holdLines(t *testing.T) (reached chan struct{}, release func()) {
	reached, gate := make(chan struct{}, 8), make(chan struct{})
	beforeLine = func() { reached <- struct{}{}; <-gate }
	var once sync.Once
	release = func() { once.Do(func() { close(gate) }) }
	t.Cleanup(func() { beforeLine = nil })
	return reached, release
}

// One connection per request, so nothing waits on a connection the relay is still serving.
var fresh = &http.Client{Transport: &http.Transport{DisableKeepAlives: true}}

func answered(t *testing.T, base string) {
	t.Helper()
	resp, err := fresh.Post(base+"/api/v1/chat/completions", "application/json",
		strings.NewReader(`{"model":"meta/muse-ember-1.1:free","messages":[]}`))
	if err != nil || resp.StatusCode != 200 {
		t.Fatalf("relay: %v %v", err, resp)
	}
	io.Copy(io.Discard, resp.Body)
	resp.Body.Close()
}

func plainAnswer(w http.ResponseWriter, r *http.Request) {
	if r.URL.Path == "/api/v1/generation" {
		http.NotFound(w, r) // the record lags
		return
	}
	w.Header().Set("Content-Type", "application/json")
	io.WriteString(w, `{"id":"gen-late","choices":[{"finish_reason":"stop"}],"usage":{"prompt_tokens":9,"completion_tokens":4,"cost":0}}`)
}

// The race behind #270: the agent has the whole answer before the relay writes its line. A drain must not end before
// that line, and a lookup still waiting for the lagging record logs what it found before the relay says it drained.
func TestADrainWritesTheLineOfARequestTheAgentAlreadyHas(t *testing.T) {
	base, handler, server, log, reached, release := served(t, plainAnswer)
	answered(t, base)
	<-reached
	drained := make(chan bool, 1)
	go func() { drained <- handler.drain(server, 5*time.Second) }()
	time.Sleep(100 * time.Millisecond)
	select {
	case <-drained:
		t.Fatal("the drain ended before the request's line was written")
	default:
	}
	if _, err := fresh.Get(base + "/api/v1/models"); err == nil {
		t.Error("a draining relay took a new connection")
	}
	release()
	if !<-drained {
		t.Fatal("the drain ran out of time")
	}
	got := strings.Join(events(log), " ")
	if got != "/api/v1/chat/completions record drained" {
		t.Fatalf("lines: %s", got)
	}
}

func TestADrainThatRunsOutOfTimeSaysSo(t *testing.T) {
	base, handler, server, log, reached, release := served(t, plainAnswer)
	answered(t, base)
	<-reached
	started := time.Now()
	if handler.drain(server, 200*time.Millisecond) {
		t.Fatal("a drain with a request still running reported itself complete")
	}
	if waited := time.Since(started); waited > 2*time.Second {
		t.Fatalf("the drain took %v", waited)
	}
	if got := events(log); got[len(got)-1] != "undrained" {
		t.Fatalf("lines: %v", got)
	}
	release()
	find(log, func(m map[string]any) bool { return m["event"] == "record" }, 2*time.Second)
}

// TestRelayProcess is the relay itself, run by the test below as a separate process.
func TestRelayProcess(t *testing.T) {
	if os.Getenv("WORDPERCH_RELAY_PROCESS") != "1" {
		t.Skip("the relay's own process, for TestTheRelayDrainsWhenTheServerStopsIt")
	}
	os.Args = []string{"relay", "-listen", "127.0.0.1:0", "-key", "-", "-model", "meta/muse-ember-1.1:free"}
	main()
	os.Exit(0)
}

func TestTheRelayDrainsWhenTheServerStopsIt(t *testing.T) {
	cmd := exec.Command(os.Args[0], "-test.run=^TestRelayProcess$")
	cmd.Env = append(os.Environ(), "WORDPERCH_RELAY_PROCESS=1", "HTTPS_PROXY=")
	cmd.Stdin = strings.NewReader(`{"bearer":"` + testKey + `"}`)
	out, err := cmd.StdoutPipe()
	if err != nil {
		t.Fatal(err)
	}
	if err := cmd.Start(); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { cmd.Process.Kill() })
	lines := bufio.NewScanner(out)
	var events []string
	for lines.Scan() {
		var m map[string]any
		if json.Unmarshal(lines.Bytes(), &m) == nil {
			events = append(events, m["event"].(string))
			if m["event"] == "start" {
				cmd.Process.Signal(syscall.SIGTERM)
			}
		}
	}
	if err := cmd.Wait(); err != nil {
		t.Fatalf("the relay did not exit cleanly: %v", err)
	}
	if strings.Join(events, " ") != "start drained" {
		t.Fatalf("lines: %v", events)
	}
}
