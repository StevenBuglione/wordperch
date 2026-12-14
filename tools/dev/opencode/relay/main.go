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
// when it resolves to public addresses. A request body that names a model must name the one model
// the relay was started for. It writes one JSON line per request: method, path, model, status,
// bytes and time. It never records bodies, headers or the key.
package main

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"flag"
	"io"
	"net"
	"net/http"
	"net/http/httputil"
	"net/url"
	"os"
	"strings"
	"sync"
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
	proxy *httputil.ReverseProxy
	model string
}

func newRelay(upstream *url.URL, key, model string, transport http.RoundTripper) *relay {
	proxy := &httputil.ReverseProxy{
		Rewrite: func(r *httputil.ProxyRequest) {
			r.SetURL(upstream)
			r.Out.Host = upstream.Host
			for _, name := range []string{"Authorization", "Cookie", "Proxy-Authorization", "X-Forwarded-For",
				"X-Forwarded-Host", "X-Forwarded-Proto", "Forwarded"} {
				r.Out.Header.Del(name)
			}
			r.Out.Header.Set("Authorization", "Bearer "+key)
		},
		Transport:     transport,
		FlushInterval: -1, // stream server-sent events as they arrive
		ErrorHandler: func(w http.ResponseWriter, r *http.Request, err error) {
			w.WriteHeader(http.StatusBadGateway)
		},
	}
	return &relay{proxy: proxy, model: model}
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

func (rl *relay) ServeHTTP(w http.ResponseWriter, r *http.Request) {
	start := time.Now()
	entry := map[string]any{"method": r.Method, "path": r.URL.Path}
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
	if r.Method == http.MethodPost {
		body, err := io.ReadAll(io.LimitReader(r.Body, 8<<20+1))
		if err != nil || len(body) > 8<<20 {
			refuse("body")
			return
		}
		var named struct {
			Model *string `json:"model"`
		}
		if json.Unmarshal(body, &named) != nil {
			refuse("body")
			return
		}
		if named.Model != nil {
			entry["model"] = *named.Model
			if *named.Model != rl.model {
				refuse("model")
				return
			}
		}
		r.Body = io.NopCloser(bytes.NewReader(body))
		r.ContentLength = int64(len(body))
	}
	out := &counter{ResponseWriter: w}
	rl.proxy.ServeHTTP(out, r)
	entry["decision"], entry["status"], entry["down"] = "allow", out.status, out.bytes
	entry["ms"] = time.Since(start).Milliseconds()
	record(entry)
}

func public(ip net.IP) bool {
	return !(ip.IsLoopback() || ip.IsPrivate() || ip.IsLinkLocalUnicast() || ip.IsLinkLocalMulticast() ||
		ip.IsMulticast() || ip.IsUnspecified() || ip.IsInterfaceLocalMulticast())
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
	flag.Parse()
	if *model == "" {
		os.Stderr.WriteString("relay: needs a model\n")
		os.Exit(2)
	}
	key, err := readKey(*keyFile)
	if err != nil {
		// The error names the path or the record's shape, never its contents.
		os.Stderr.WriteString("relay: key record: " + err.Error() + "\n")
		os.Exit(2)
	}
	upstream := &url.URL{Scheme: "https", Host: *host}
	record(map[string]any{"event": "start", "upstream": *host, "model": *model})
	server := &http.Server{Addr: *listen, Handler: newRelay(upstream, key, *model, upstreamTransport(*host)),
		ReadHeaderTimeout: 15 * time.Second}
	if err := server.ListenAndServe(); err != nil {
		os.Exit(3)
	}
}
