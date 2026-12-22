// The bridge (#215): WordPerch's own tools for an agent in a sandbox that has no other way to reach the server. One runs
// on each harness's internal network. It passes every MCP request, with its turn token, to the server over standard
// output; the server answers on standard input. The server checks the token, the reader, the book and the turn's
// budget: the bridge holds no book text and decides nothing but the form of a request.
//
// Lines out: {"event":"start"}, then {"request":n,"authorization":"Bearer wpt_…","body":"…"} for each request.
// Lines in: {"request":n,"status":200,"body":"…"}. Standard input closing ends the bridge.
package main

import (
	"bufio"
	"encoding/json"
	"io"
	"net"
	"net/http"
	"os"
	"regexp"
	"sync"
	"time"
)

const bridgeBody = 64 << 10

var turnBearer = regexp.MustCompile(`^Bearer wpt_[A-Za-z0-9_-]{43}$`)

type bridgeRequest struct {
	Request       int64  `json:"request"`
	Authorization string `json:"authorization"`
	Body          string `json:"body"`
}

type bridgeAnswer struct {
	Request int64  `json:"request"`
	Status  int    `json:"status"`
	Body    string `json:"body"`
}

type bridge struct {
	mu      sync.Mutex
	out     *json.Encoder
	next    int64
	waiting map[int64]chan bridgeAnswer
	timeout time.Duration
}

func newBridge(out io.Writer) *bridge {
	return &bridge{out: json.NewEncoder(out), waiting: map[int64]chan bridgeAnswer{}, timeout: 60 * time.Second}
}

func (b *bridge) send(v any) {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.out.Encode(v)
}

// answers reads the server's answers until standard input closes.
func (b *bridge) answers(in io.Reader) {
	scanner := bufio.NewScanner(in)
	scanner.Buffer(make([]byte, 64<<10), 4<<20)
	for scanner.Scan() {
		var a bridgeAnswer
		if json.Unmarshal(scanner.Bytes(), &a) != nil {
			continue
		}
		b.mu.Lock()
		ch := b.waiting[a.Request]
		delete(b.waiting, a.Request)
		b.mu.Unlock()
		if ch != nil {
			ch <- a
		}
	}
}

func (b *bridge) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Cache-Control", "no-store")
	if r.URL.Path != "/mcp" {
		http.NotFound(w, r)
		return
	}
	if r.Method != http.MethodPost {
		w.Header().Set("Allow", "POST")
		w.WriteHeader(http.StatusMethodNotAllowed)
		return
	}
	auth := r.Header.Get("Authorization")
	if !turnBearer.MatchString(auth) {
		w.Header().Set("WWW-Authenticate", `Bearer realm="WordPerch agents"`)
		w.WriteHeader(http.StatusUnauthorized)
		return
	}
	body, err := io.ReadAll(io.LimitReader(r.Body, bridgeBody+1))
	if err != nil || len(body) > bridgeBody {
		w.WriteHeader(http.StatusRequestEntityTooLarge)
		return
	}
	ch := make(chan bridgeAnswer, 1)
	b.mu.Lock()
	b.next++
	id := b.next
	b.waiting[id] = ch
	b.mu.Unlock()
	b.send(bridgeRequest{id, auth, string(body)})
	select {
	case a := <-ch:
		if a.Status < 200 || a.Status > 599 {
			a.Status = http.StatusBadGateway
		}
		if a.Body != "" {
			w.Header().Set("Content-Type", "application/json")
		}
		if a.Status == http.StatusUnauthorized {
			w.Header().Set("WWW-Authenticate", `Bearer realm="WordPerch agents"`)
		}
		w.WriteHeader(a.Status)
		io.WriteString(w, a.Body)
	case <-time.After(b.timeout):
		b.mu.Lock()
		delete(b.waiting, id)
		b.mu.Unlock()
		w.WriteHeader(http.StatusGatewayTimeout)
	}
}

func main() {
	b := newBridge(os.Stdout)
	go func() {
		b.answers(os.Stdin)
		os.Exit(0)
	}()
	listener, err := net.Listen("tcp", ":8090")
	if err != nil {
		os.Exit(3)
	}
	b.send(map[string]any{"event": "start"})
	if err := http.Serve(listener, b); err != nil {
		os.Exit(3)
	}
}
