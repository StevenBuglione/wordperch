// Key relay for sandboxed agent programs (#154, #157, #162).
//
//	relay -listen :8080 -key /run/wordperch/openrouter.json -model meta/muse-ember-1.1:free
//
// The agent's container holds no provider key. It sends plain HTTP on the trial's internal network
// to this relay, which replaces any Authorization header with the kept key and forwards the
// request over TLS to OpenRouter's API. So no file, environment or process the agent can reach,
// through a tool or a planted link, contains the key.
//
// The relay forwards only GET and POST under /api/v1/, only to the one upstream host, and only
// when it resolves to public addresses. It writes one JSON line per request: method, path, model,
// status, bytes and time. It never records bodies, headers or the key. A request meant for another host, sent here as to a
// proxy, is refused and its line names that host.
//
// The model is pinned here, outside the agent's reach (#160). Every POST must name the one model
// the relay was started for, with no fallback list naming any other. A refused model is logged by
// name. The model catalogues (GET /api/v1/models and /api/v1/models/user) are answered with that
// one model only; detail pages for any other model are refused. The pin holds
// whatever key the relay carries, including a reader's own key with no spending ceiling.
//
// Receipts come from here too (#159). OpenCode never exposes OpenRouter's generation id, so the
// relay reads it as each completion passes through unchanged, together with the finish reason and
// the usage figures the response reports, and adds them to that request's line with its outcome:
// "complete" when the response ended, "client_closed" when the agent hung up first (a cancel).
// It then reads OpenRouter's generation record for that id, retrying while the record lags, and
// logs the record's tokens, cost, provider, finish and `cancelled` as an "event":"record" line.
// None of this reads or keeps any text of the request or the answer.
//
// The server stops the relay with SIGTERM once the agent is gone, then reads its log to the end (#270). The relay takes
// no new connection, lets every request in flight finish and write its line (written on the way out of its handler,
// just after the agent had the response), stops waiting for lagging records and logs what each lookup found. Then it
// writes "event":"drained" as its last line and exits 0. If that takes longer than -drain, it writes
// "event":"undrained" and exits 4, and the server treats the log as incomplete. Every line is written whole, unbuffered.
//
// The server's use (#157): `-key -` reads the key record from standard input, which the server
// writes and closes, so the key is never in a file, an image or the container's configuration.
// `-body` is a JSON object whose fields replace the same fields of every completion request:
// the server's routing (one endpoint, no fallbacks, a $0 price ceiling), the answer's schema and
// its length. OpenCode's own settings can't change them. With HTTPS_PROXY set, the relay reaches
// its upstream only through that proxy, the server's egress proxy for this provider.
//
// `-request-limit` and `-answer-limit` are the most, in dollars, that one completion and the whole answer may cost.
// An answer that uses tools is several completions, each longer than the one before. Before a completion is sent, the
// relay works out the most it can cost: a token for every byte it sends, and all of `max_tokens`, at the endpoint's
// prices, both from `-body`. It refuses a completion that could cost more than one may, or that could take the answer
// past its limit on top of what was already spent. What a completion reports as its cost then replaces that estimate; one
// that never says keeps it.
package main

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"flag"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/http/httputil"
	"net/url"
	"os"
	"os/signal"
	"strconv"
	"strings"
	"sync"
	"syscall"
	"time"
)

var (
	logMu sync.Mutex
	logTo io.Writer = os.Stdout
)

func record(fields map[string]any) {
	fields["time"] = time.Now().UTC().Format("2006-01-02T15:04:05.000Z")
	logMu.Lock()
	defer logMu.Unlock()
	json.NewEncoder(logTo).Encode(fields)
}

// readKey takes the bearer from the lab's JSON key record, wherever it sits in the record. The
// value never leaves this process except in the Authorization header sent to the upstream.
func readKey(path string) (string, error) {
	data, err := os.ReadFile(path)
	if err != nil {
		return "", err
	}
	var record any
	if json.Unmarshal(data, &record) != nil {
		return "", errors.New("not JSON")
	}
	if bearer := findBearer(record); bearer != "" {
		return bearer, nil
	}
	return "", errors.New("no bearer in the key record")
}

func findBearer(node any) string {
	switch v := node.(type) {
	case map[string]any:
		if s, ok := v["bearer"].(string); ok && s != "" {
			return s
		}
		for _, child := range v {
			if s := findBearer(child); s != "" {
				return s
			}
		}
	case []any:
		for _, child := range v {
			if s := findBearer(child); s != "" {
				return s
			}
		}
	}
	return ""
}

type relay struct {
	proxy    *httputil.ReverseProxy
	model    string
	pinned   map[string]json.RawMessage
	budget   *budget
	records  *records
	inflight sync.WaitGroup
}

// readKeyFrom reads the key record from r, at most 64 KiB, as readKey reads it from a file.
func readKeyFrom(r io.Reader) (string, error) {
	data, err := io.ReadAll(io.LimitReader(r, 64<<10+1))
	if err != nil || len(data) > 64<<10 {
		return "", errors.New("unreadable")
	}
	var record any
	if json.Unmarshal(data, &record) != nil {
		return "", errors.New("not JSON")
	}
	if bearer := findBearer(record); bearer != "" {
		return bearer, nil
	}
	return "", errors.New("no bearer in the key record")
}

// budget holds what one completion and one answer may cost, in dollars, and what this answer has cost so far.
type budget struct {
	request, answer    float64
	prompt, completion float64 // dollars for each token
	output             float64 // the most tokens a completion may write
	mu                 sync.Mutex
	spent              float64
}

// parseBudget reads the two limits, both or neither. The prices and the longest answer are the server's own, from -body.
func parseBudget(request, answer string, pinned map[string]json.RawMessage) (*budget, error) {
	if request == "" && answer == "" {
		return nil, nil
	}
	b := &budget{}
	var err error
	if b.request, err = dollars(request); err != nil {
		return nil, errors.New("-request-limit: " + err.Error())
	}
	if b.answer, err = dollars(answer); err != nil {
		return nil, errors.New("-answer-limit: " + err.Error())
	}
	var provider struct {
		Most struct {
			Prompt     *float64 `json:"prompt"`
			Completion *float64 `json:"completion"`
		} `json:"max_price"`
	}
	var output *float64
	if json.Unmarshal(pinned["provider"], &provider) != nil || json.Unmarshal(pinned["max_tokens"], &output) != nil ||
		provider.Most.Prompt == nil || provider.Most.Completion == nil || output == nil ||
		*provider.Most.Prompt < 0 || *provider.Most.Completion < 0 || *output <= 0 {
		return nil, errors.New("a limit needs the prices and max_tokens in -body")
	}
	b.prompt, b.completion, b.output = *provider.Most.Prompt/1e6, *provider.Most.Completion/1e6, *output
	return b, nil
}

func dollars(text string) (float64, error) {
	value, err := strconv.ParseFloat(text, 64)
	if err != nil || !(value >= 0 && value <= 1000) {
		return 0, errors.New("not an amount in dollars")
	}
	return value, nil
}

// hair is a millionth of a cent, so that adding amounts up doesn't refuse one that is exactly at its limit.
const hair = 1e-8

// reserve counts the most a completion of this many bytes can cost, or says that it may not be sent.
func (b *budget) reserve(bytes int64) (float64, bool) {
	most := float64(bytes)*b.prompt + b.output*b.completion
	b.mu.Lock()
	defer b.mu.Unlock()
	if most > b.request+hair || b.spent+most > b.answer+hair {
		return 0, false
	}
	b.spent += most
	return most, true
}

func (b *budget) correct(by float64) {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.spent += by
}

// parsePinned reads -body: a JSON object, or nothing.
func parsePinned(text string) (map[string]json.RawMessage, error) {
	if text == "" {
		return nil, nil
	}
	var pinned map[string]json.RawMessage
	if json.Unmarshal([]byte(text), &pinned) != nil || pinned == nil {
		return nil, errors.New("-body must be a JSON object")
	}
	for _, name := range []string{"model", "models", "messages", "stream"} {
		if _, ok := pinned[name]; ok {
			return nil, errors.New("-body may not set " + name)
		}
	}
	return pinned, nil
}

// usage is what a completion reports about itself. OpenRouter's counts are the upstream's own.
type usage struct {
	PromptTokens     *int64   `json:"prompt_tokens"`
	CompletionTokens *int64   `json:"completion_tokens"`
	Cost             *float64 `json:"cost"`
}

// generation watches one completion's response body as the proxy copies it, unchanged, and keeps
// only OpenRouter's generation id, the finish reason, the usage figures and an error code.
type generation struct {
	io.ReadCloser
	sse    bool
	buf    []byte
	mu     sync.Mutex
	id     string
	finish string
	usage  *usage
	code   any
	eof    bool
	// budget counts this completion at counted dollars until it says what it cost.
	budget  *budget
	counted float64
}

// costs replaces what this completion counts as. The agent hasn't had the end of the answer when it is read, so its
// next completion is measured against what this one really cost.
func (g *generation) costs(dollars float64) {
	if g.budget != nil && dollars >= 0 {
		g.budget.correct(dollars - g.counted)
		g.counted = dollars
	}
}

const maxWatched = 8 << 20

type chunk struct {
	ID      string `json:"id"`
	Choices []struct {
		FinishReason *string `json:"finish_reason"`
	} `json:"choices"`
	Usage *usage `json:"usage"`
	Error *struct {
		Code any `json:"code"`
	} `json:"error"`
}

func (g *generation) take(data []byte) {
	var c chunk
	if json.Unmarshal(data, &c) != nil {
		return
	}
	if c.ID != "" && g.id == "" {
		g.id = c.ID
	}
	for _, choice := range c.Choices {
		if choice.FinishReason != nil && *choice.FinishReason != "" {
			g.finish = *choice.FinishReason
		}
	}
	if c.Usage != nil {
		g.usage = c.Usage
		if c.Usage.Cost != nil {
			g.costs(*c.Usage.Cost)
		}
	}
	if c.Error != nil {
		g.code = c.Error.Code
	}
}

func (g *generation) Read(p []byte) (int, error) {
	n, err := g.ReadCloser.Read(p)
	g.mu.Lock()
	defer g.mu.Unlock()
	if len(g.buf)+n <= maxWatched {
		g.buf = append(g.buf, p[:n]...)
	} else {
		g.buf = g.buf[:0] // a line this long is no event the relay needs
	}
	if g.sse {
		for {
			end := bytes.IndexByte(g.buf, '\n')
			if end < 0 {
				break
			}
			line := bytes.TrimSpace(g.buf[:end])
			g.buf = g.buf[end+1:]
			if data, ok := bytes.CutPrefix(line, []byte("data:")); ok {
				g.take(bytes.TrimSpace(data))
			}
		}
	}
	if err == io.EOF {
		g.eof = true
		if !g.sse {
			g.take(g.buf)
		}
	}
	return n, err
}

// facts adds what the response said about itself to the request's log line.
func (g *generation) facts(entry map[string]any) {
	g.mu.Lock()
	defer g.mu.Unlock()
	if g.id != "" {
		entry["generation"] = g.id
	}
	if g.finish != "" {
		entry["finish"] = g.finish
	}
	if g.code != nil {
		entry["error_code"] = g.code
	}
	if g.usage != nil {
		entry["usage"] = g.usage
	}
	if g.eof {
		entry["outcome"] = "complete"
	} else {
		entry["outcome"] = "client_closed"
	}
}

type slotKey struct{}

// slot carries a completion's answer from the proxy back to its request's line, and what was reserved for it to the answer.
type slot struct {
	watched  *generation
	reserved float64
}

// beforeLine runs just before a request's line is written; tests hold it there to widen the moment after the agent
// had the response and before the line exists. Nil in the relay itself.
var beforeLine func()

// records reads OpenRouter's generation record for each id the relay saw, after the response.
type records struct {
	client *http.Client
	base   *url.URL
	key    string
	every  time.Duration
	limit  time.Duration
	// stopping closes when the relay drains: a lookup waiting for a lagging record gives up. ctx ends when the drain
	// runs out of time, and with it any lookup still in flight.
	stopping chan struct{}
	stopOnce sync.Once
	ctx      context.Context
	cancel   context.CancelFunc
}

func newRecords(client *http.Client, base *url.URL, key string) *records {
	ctx, cancel := context.WithCancel(context.Background())
	return &records{client: client, base: base, key: key, every: 15 * time.Second, limit: 3 * time.Minute,
		stopping: make(chan struct{}), ctx: ctx, cancel: cancel}
}

func (rs *records) stop() { rs.stopOnce.Do(func() { close(rs.stopping) }) }

// pause waits before the next attempt; false when the relay is draining.
func (rs *records) pause() bool {
	timer := time.NewTimer(rs.every)
	defer timer.Stop()
	select {
	case <-timer.C:
		return true
	case <-rs.stopping:
		return false
	}
}

// The record's fields that make a receipt. Nothing else in it is logged.
var recordFields = []string{"model", "provider_name", "total_cost", "tokens_prompt", "tokens_completion",
	"native_tokens_prompt", "native_tokens_completion", "native_tokens_reasoning", "finish_reason",
	"native_finish_reason", "cancelled", "streamed", "is_byok", "upstream_id"}

func (rs *records) fetch(id string) {
	deadline := time.Now().Add(rs.limit)
	for attempt := 1; ; attempt++ {
		status, data := rs.once(id)
		if status == http.StatusOK && data != nil {
			line := map[string]any{"event": "record", "generation": id, "found": true, "attempts": attempt}
			for _, name := range recordFields {
				if value, ok := data[name]; ok {
					line[name] = value
				}
			}
			record(line)
			return
		}
		// 404 while the record lags; anything else is retried the same way until the limit, or until the relay drains.
		if time.Now().Add(rs.every).After(deadline) || !rs.pause() {
			record(map[string]any{"event": "record", "generation": id, "found": false, "attempts": attempt, "status": status})
			return
		}
	}
}

func (rs *records) once(id string) (int, map[string]any) {
	target := *rs.base
	target.Path = "/api/v1/generation"
	target.RawQuery = url.Values{"id": {id}}.Encode()
	req, _ := http.NewRequestWithContext(rs.ctx, http.MethodGet, target.String(), nil)
	req.Header.Set("Authorization", "Bearer "+rs.key)
	resp, err := rs.client.Do(req)
	if err != nil {
		return 0, nil
	}
	defer resp.Body.Close()
	var body struct {
		Data map[string]any `json:"data"`
	}
	if resp.StatusCode != http.StatusOK || json.NewDecoder(io.LimitReader(resp.Body, 1<<20)).Decode(&body) != nil {
		return resp.StatusCode, nil
	}
	return resp.StatusCode, body.Data
}

// completions are the paths whose responses carry a generation id.
func completion(path string) bool {
	return path == "/api/v1/chat/completions" || path == "/api/v1/completions" || path == "/api/v1/responses"
}

const catalogue = "/api/v1/models"

// catalogues are the model lists the agent may read, each answered with the pinned model only:
// OpenRouter's whole catalogue, and the account's own list, which OpenCode 2.5.1 reads.
var catalogues = map[string]bool{catalogue: true, catalogue + "/user": true}

// onlyPinned keeps the pinned model's entry in OpenRouter's model catalogue and drops the rest.
// Anything it cannot read is an error, so the agent never sees an unfiltered list.
func onlyPinned(resp *http.Response, model string) error {
	body, err := io.ReadAll(io.LimitReader(resp.Body, 32<<20+1))
	resp.Body.Close()
	if err != nil || len(body) > 32<<20 {
		return errors.New("catalogue unreadable: read")
	}
	var list struct {
		Data []json.RawMessage `json:"data"`
	}
	if err := json.Unmarshal(body, &list); err != nil {
		return fmt.Errorf("catalogue unreadable: %d bytes, encoding %q, type %q", len(body),
			resp.Header.Get("Content-Encoding"), resp.Header.Get("Content-Type"))
	}
	kept := []json.RawMessage{}
	for _, entry := range list.Data {
		var named struct {
			ID string `json:"id"`
		}
		if json.Unmarshal(entry, &named) == nil && named.ID == model {
			kept = append(kept, entry)
		}
	}
	out, _ := json.Marshal(map[string]any{"data": kept})
	resp.Body = io.NopCloser(bytes.NewReader(out))
	resp.ContentLength = int64(len(out))
	resp.Header.Set("Content-Length", strconv.Itoa(len(out)))
	resp.Header.Del("Content-Encoding")
	resp.Header.Del("ETag")
	record(map[string]any{"event": "catalogue", "path": resp.Request.URL.Path, "listed": len(list.Data), "kept": len(kept)})
	return nil
}

func newRelay(upstream *url.URL, key, model string, transport http.RoundTripper) *relay {
	rs := newRecords(&http.Client{Transport: transport, Timeout: 30 * time.Second}, upstream, key)
	rl := &relay{model: model, records: rs}
	rl.proxy = &httputil.ReverseProxy{
		Rewrite: func(r *httputil.ProxyRequest) {
			r.SetURL(upstream)
			r.Out.Host = upstream.Host
			for _, name := range []string{"Authorization", "Cookie", "Proxy-Authorization", "X-Forwarded-For",
				"X-Forwarded-Host", "X-Forwarded-Proto", "Forwarded"} {
				r.Out.Header.Del(name)
			}
			r.Out.Header.Set("Authorization", "Bearer "+key)
			// Read responses in plain text, so the catalogue can be filtered and completions read.
			// The transport still asks for gzip itself and decompresses it.
			r.Out.Header.Del("Accept-Encoding")
		},
		ModifyResponse: func(resp *http.Response) error {
			if catalogues[resp.Request.URL.Path] && resp.StatusCode == http.StatusOK {
				return onlyPinned(resp, model)
			}
			if slot, ok := resp.Request.Context().Value(slotKey{}).(*slot); ok && completion(resp.Request.URL.Path) {
				g := &generation{ReadCloser: resp.Body, budget: rl.budget, counted: slot.reserved,
					sse: strings.HasPrefix(resp.Header.Get("Content-Type"), "text/event-stream")}
				if resp.StatusCode >= 400 {
					g.costs(0) // OpenRouter charges nothing for a completion it refused
				}
				resp.Body = g
				slot.watched = g
			}
			return nil
		},
		Transport:     transport,
		FlushInterval: -1, // stream server-sent events as they arrive
		ErrorHandler: func(w http.ResponseWriter, r *http.Request, err error) {
			// The error is the relay's own words or the transport's; it never holds a body or the key.
			record(map[string]any{"event": "upstream-error", "path": r.URL.Path, "error": err.Error()})
			w.WriteHeader(http.StatusBadGateway)
		},
	}
	return rl
}

type counter struct {
	http.ResponseWriter
	status int
	bytes  int64
}

func (c *counter) WriteHeader(code int) { c.status = code; c.ResponseWriter.WriteHeader(code) }
func (c *counter) Write(b []byte) (int, error) {
	if c.status == 0 {
		c.status = http.StatusOK
	}
	n, err := c.ResponseWriter.Write(b)
	c.bytes += int64(n)
	return n, err
}
func (c *counter) Flush() {
	if f, ok := c.ResponseWriter.(http.Flusher); ok {
		f.Flush()
	}
}

// elsewhere is the host a request asks this relay to pass it on to, as if the relay were a proxy. The agent's only way
// out is this relay, so its attempts to reach anything else (a catalogue, telemetry, an update) end here, and the log
// names them (#236). Only the host name and port are kept. It is empty for the relay's own API, which OpenCode also asks
// for in a proxy's form.
func elsewhere(r *http.Request) string {
	if r.Method != http.MethodConnect && !r.URL.IsAbs() {
		return ""
	}
	host := strings.ToLower(r.Host)
	if own, ok := r.Context().Value(http.LocalAddrContextKey).(net.Addr); ok && own.String() == host {
		return ""
	}
	if len(host) > 260 {
		host = host[:260]
	}
	return host
}

func (rl *relay) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	start := time.Now()
	entry := map[string]any{"method": r.Method, "path": r.URL.Path}
	if host := elsewhere(r); host != "" {
		entry["host"] = host
	}
	refuse := func(why string) {
		entry["decision"], entry["reason"] = "deny", why
		record(entry)
		http.Error(w, "refused by the WordPerch relay: "+why, http.StatusForbidden)
	}
	if r.Method != http.MethodGet && r.Method != http.MethodPost {
		refuse("method")
		return
	}
	if !strings.HasPrefix(r.URL.Path, "/api/v1/") || strings.Contains(r.URL.Path, "..") {
		refuse("path")
		return
	}
	if strings.HasPrefix(r.URL.Path, catalogue+"/") && !catalogues[r.URL.Path] && !strings.HasPrefix(r.URL.Path, catalogue+"/"+rl.model+"/") {
		// Another model's details or endpoints.
		entry["model"] = strings.TrimPrefix(r.URL.Path, catalogue+"/")
		refuse("model")
		return
	}
	if r.Method == http.MethodPost {
		body, err := io.ReadAll(io.LimitReader(r.Body, 8<<20+1))
		if err != nil || len(body) > 8<<20 {
			refuse("body")
			return
		}
		var named struct {
			Model  *string          `json:"model"`
			Models *json.RawMessage `json:"models"`
		}
		if json.Unmarshal(body, &named) != nil {
			refuse("body")
			return
		}
		if named.Model == nil {
			// Without a model, OpenRouter would use the account's default one.
			refuse("model")
			return
		}
		entry["model"] = *named.Model
		if *named.Model != rl.model {
			refuse("model")
			return
		}
		if named.Models != nil {
			// OpenRouter's fallback list: it may only repeat the pinned model.
			var fallbacks []string
			if json.Unmarshal(*named.Models, &fallbacks) != nil {
				refuse("model")
				return
			}
			for _, m := range fallbacks {
				if m != rl.model {
					entry["model"] = m
					refuse("model")
					return
				}
			}
		}
		if rl.pinned != nil && completion(r.URL.Path) {
			// The server's own fields win over whatever the agent sent.
			var fields map[string]json.RawMessage
			if json.Unmarshal(body, &fields) != nil || fields == nil {
				refuse("body")
				return
			}
			for name, value := range rl.pinned {
				fields[name] = value
			}
			body, _ = json.Marshal(fields)
			entry["pinned"] = true
		}
		r.Body = io.NopCloser(bytes.NewReader(body))
		r.ContentLength = int64(len(body))
		r.Header.Del("Content-Length")
	}
	answer := &slot{}
	if rl.budget != nil && r.Method == http.MethodPost {
		most, ok := rl.budget.reserve(r.ContentLength)
		if !ok {
			refuse("limit")
			return
		}
		answer.reserved = most
	}
	if r.Method == http.MethodPost && completion(r.URL.Path) {
		r = r.WithContext(context.WithValue(r.Context(), slotKey{}, answer))
	}
	out := &counter{ResponseWriter: w}
	// When the agent hangs up mid-stream the proxy aborts the handler with a panic, so the line,
	// with its client_closed outcome, is written on the way out.
	defer func() {
		entry["decision"], entry["status"], entry["down"] = "allow", out.status, out.bytes
		entry["ms"] = time.Since(start).Milliseconds()
		if answer.watched != nil {
			answer.watched.facts(entry)
		}
		if beforeLine != nil {
			beforeLine()
		}
		record(entry)
		if id, ok := entry["generation"].(string); ok && rl.records != nil {
			rl.inflight.Add(1)
			go func() { defer rl.inflight.Done(); rl.records.fetch(id) }()
		}
	}()
	rl.proxy.ServeHTTP(out, r)
}

// drain stops the relay within limit: server takes no new connection and each request in flight runs to its end
// and writes its line; then lookups stop waiting for lagging records and log what they found. The last line says
// whether all of it finished in time.
func (rl *relay) drain(server *http.Server, limit time.Duration) bool {
	ctx, cancel := context.WithTimeout(context.Background(), limit)
	defer cancel()
	clean := server.Shutdown(ctx) == nil
	rl.records.stop()
	// Every handler has returned once Shutdown has, so no lookup starts while this waits. A handler still running
	// after a timeout could, which a WaitGroup doesn't allow: the drain has failed by then anyway.
	if clean {
		done := make(chan struct{})
		go func() { rl.inflight.Wait(); close(done) }()
		select {
		case <-done:
		case <-ctx.Done():
			clean = false
		}
	}
	rl.records.cancel()
	if clean {
		record(map[string]any{"event": "drained"})
	} else {
		record(map[string]any{"event": "undrained"})
	}
	return clean
}

func public(ip net.IP) bool {
	return !(ip.IsLoopback() || ip.IsPrivate() || ip.IsLinkLocalUnicast() || ip.IsLinkLocalMulticast() ||
		ip.IsMulticast() || ip.IsUnspecified() || ip.IsInterfaceLocalMulticast())
}

// proxiedTransport reaches only the upstream host on port 443, and only through proxy, which
// admits the upstream alone and checks its addresses itself (the server's egress proxy).
func proxiedTransport(host string, proxy *url.URL) *http.Transport {
	return &http.Transport{
		Proxy: func(r *http.Request) (*url.URL, error) {
			if r.URL.Hostname() != host || (r.URL.Port() != "" && r.URL.Port() != "443") || r.URL.Scheme != "https" {
				return nil, errors.New("relay reaches only its upstream")
			}
			return proxy, nil
		},
		DialContext: func(ctx context.Context, network, addr string) (net.Conn, error) {
			if addr != proxy.Host {
				return nil, errors.New("relay dials only its proxy")
			}
			var d net.Dialer
			return d.DialContext(ctx, "tcp", addr)
		},
		ForceAttemptHTTP2:     true,
		TLSHandshakeTimeout:   10 * time.Second,
		ResponseHeaderTimeout: 120 * time.Second,
	}
}

// proxyFromEnvironment is the HTTPS_PROXY the server's sandbox sets, if any: http://host:port only.
func proxyFromEnvironment() (*url.URL, error) {
	value := os.Getenv("HTTPS_PROXY")
	if value == "" {
		return nil, nil
	}
	proxy, err := url.Parse(value)
	if err != nil || proxy.Scheme != "http" || proxy.Port() == "" || proxy.User != nil || (proxy.Path != "" && proxy.Path != "/") {
		return nil, errors.New("HTTPS_PROXY must be http://host:port")
	}
	return proxy, nil
}

// upstreamTransport dials only the upstream host on port 443, and only its public addresses.
func upstreamTransport(host string) *http.Transport {
	return &http.Transport{
		Proxy: nil,
		DialContext: func(ctx context.Context, network, addr string) (net.Conn, error) {
			h, port, err := net.SplitHostPort(addr)
			if err != nil || h != host || port != "443" {
				return nil, errors.New("relay dials only its upstream")
			}
			addrs, err := net.DefaultResolver.LookupIPAddr(ctx, h)
			if err != nil || len(addrs) == 0 {
				return nil, errors.New("dns")
			}
			for _, a := range addrs {
				if !public(a.IP) {
					return nil, errors.New("private address")
				}
			}
			var d net.Dialer
			return d.DialContext(ctx, "tcp", net.JoinHostPort(addrs[0].IP.String(), port))
		},
		ForceAttemptHTTP2:     true,
		TLSHandshakeTimeout:   10 * time.Second,
		ResponseHeaderTimeout: 120 * time.Second,
	}
}

func main() {
	listen := flag.String("listen", ":8080", "address to listen on")
	keyFile := flag.String("key", "/run/wordperch/openrouter.json", "the kept key record")
	host := flag.String("upstream", "openrouter.ai", "the one upstream host")
	model := flag.String("model", "", "the one model a request may name")
	every := flag.Duration("record-every", 15*time.Second, "how often to ask for a lagging generation record")
	limit := flag.Duration("record-for", 3*time.Minute, "how long to keep asking")
	pinnedBody := flag.String("body", "", "JSON fields that replace the same fields of every completion request")
	requestLimit := flag.String("request-limit", "", "the most one completion may cost, in dollars")
	answerLimit := flag.String("answer-limit", "", "the most all completions together may cost, in dollars")
	drainFor := flag.Duration("drain", 5*time.Second, "how long a stop may take to finish the requests in flight")
	flag.Parse()
	if *model == "" {
		os.Stderr.WriteString("relay: needs a model\n")
		os.Exit(2)
	}
	var key string
	var err error
	if *keyFile == "-" {
		key, err = readKeyFrom(os.Stdin)
	} else {
		key, err = readKey(*keyFile)
	}
	if err != nil {
		// The error names the path or the record's shape, never its contents.
		os.Stderr.WriteString("relay: key record: " + err.Error() + "\n")
		os.Exit(2)
	}
	pinned, err := parsePinned(*pinnedBody)
	if err != nil {
		os.Stderr.WriteString("relay: " + err.Error() + "\n")
		os.Exit(2)
	}
	spending, err := parseBudget(*requestLimit, *answerLimit, pinned)
	if err != nil {
		os.Stderr.WriteString("relay: " + err.Error() + "\n")
		os.Exit(2)
	}
	proxy, err := proxyFromEnvironment()
	if err != nil {
		os.Stderr.WriteString("relay: " + err.Error() + "\n")
		os.Exit(2)
	}
	var transport http.RoundTripper = upstreamTransport(*host)
	if proxy != nil {
		transport = proxiedTransport(*host, proxy)
	}
	upstream := &url.URL{Scheme: "https", Host: *host}
	listener, err := net.Listen("tcp", *listen)
	if err != nil {
		os.Exit(3)
	}
	// A stop from here on drains the relay, even one that comes just after the line below.
	stop := make(chan os.Signal, 1)
	signal.Notify(stop, syscall.SIGTERM, os.Interrupt)
	// The server waits for this line before it starts the agent: the relay is listening by then.
	record(map[string]any{"event": "start", "upstream": *host, "model": *model, "pinned": pinned != nil, "proxied": proxy != nil})
	handler := newRelay(upstream, key, *model, transport)
	handler.pinned, handler.budget = pinned, spending
	handler.records.every, handler.records.limit = *every, *limit
	server := &http.Server{Handler: handler, ReadHeaderTimeout: 15 * time.Second}
	served := make(chan error, 1)
	go func() { served <- server.Serve(listener) }()
	select {
	case <-served:
		os.Exit(3)
	case <-stop:
	}
	if !handler.drain(server, *drainFor) {
		os.Exit(4)
	}
}
