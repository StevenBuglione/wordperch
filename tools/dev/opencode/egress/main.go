// Egress allowlist proxy for sandboxed agent programs (#154, #157).
//
//	egress -listen :3128 -allow openrouter.ai[,models.dev]
//	egress -listen :3128 -open
//	egress -listen :3128 -allow api.example.com -open
//
// The proxy sits on two container networks: the internal one, which has no route out, and an
// egress one. It accepts only HTTP CONNECT to port 443 of a host named exactly in -allow, or below
// a "*.name" entry (subdomains only), and only when every address that host resolves to is public. With -open (agent web access, #157) any
// valid host name passes the name check; the port, name and public-address rules still apply.
// Anything else gets 403. It writes one JSON
// line per event to stdout: the destination name, the decision, byte counts and times. It never
// records request content, headers or the client's credentials, and it never terminates TLS.
package main

import (
	"bufio"
	"context"
	"encoding/json"
	"flag"
	"io"
	"net"
	"net/http"
	"os"
	"strings"
	"sync"
	"sync/atomic"
	"time"
)

type event struct {
	Time     string `json:"time"`
	Event    string `json:"event"`
	ID       uint64 `json:"id,omitempty"`
	Method   string `json:"method,omitempty"`
	Host     string `json:"host,omitempty"`
	Port     string `json:"port,omitempty"`
	Decision string `json:"decision,omitempty"`
	Reason   string `json:"reason,omitempty"`
	Mode     string `json:"mode,omitempty"`
	Up       int64  `json:"up,omitempty"`
	Down     int64  `json:"down,omitempty"`
	Millis   int64  `json:"ms,omitempty"`
}

var (
	logMu sync.Mutex
	out   = json.NewEncoder(os.Stdout)
	seq   atomic.Uint64
)

func record(e event) {
	e.Time = time.Now().UTC().Format("2006-01-02T15:04:05.000Z")
	logMu.Lock()
	defer logMu.Unlock()
	out.Encode(e)
}

// Allowlist holds exact host names, and "*.example.com" entries that admit any name below
// example.com (never example.com itself). No other wildcard, no bare suffix and no IP literal.
type Allowlist map[string]bool

// anyHost marks open web access. parseAllow never produces it, because validName refuses "*".
const anyHost = "*"

func parseAllow(list string) Allowlist {
	allow := Allowlist{}
	for _, name := range strings.Split(list, ",") {
		name = strings.ToLower(strings.TrimSpace(name))
		if validName(name) || (strings.HasPrefix(name, "*.") && validName(name[2:])) {
			allow[name] = true
		}
	}
	return allow
}

func validName(name string) bool {
	if len(name) == 0 || len(name) > 253 || net.ParseIP(name) != nil || !strings.Contains(name, ".") {
		return false
	}
	for _, label := range strings.Split(name, ".") {
		if len(label) == 0 || len(label) > 63 || label[0] == '-' || label[len(label)-1] == '-' {
			return false
		}
		for _, c := range label {
			if !(c >= 'a' && c <= 'z' || c >= '0' && c <= '9' || c == '-') {
				return false
			}
		}
	}
	return true
}

// Decide checks a CONNECT target. It returns the normalised host and port, or a reason to refuse.
func (a Allowlist) Decide(method, target string) (host, port, reason string) {
	if method != http.MethodConnect {
		return "", "", "not-connect"
	}
	host, port, err := net.SplitHostPort(target)
	if err != nil {
		return "", "", "bad-target"
	}
	host = strings.ToLower(host)
	if port != "443" {
		return host, port, "port"
	}
	if !validName(host) {
		return host, port, "not-a-name"
	}
	if !a[host] && !a[anyHost] && !a.below(host) {
		return host, port, "not-allowed"
	}
	return host, port, ""
}

// below reports whether a "*.parent" entry covers host.
func (a Allowlist) below(host string) bool {
	for i := strings.IndexByte(host, '.'); i >= 0; i = strings.IndexByte(host, '.') {
		host = host[i+1:]
		if a["*."+host] {
			return true
		}
	}
	return false
}

// Mode says which rule admitted an allowed host: the recipe's list, or the owner's open web access.
func (a Allowlist) Mode(host string) string {
	if a[host] || a.below(host) {
		return "allowlist"
	}
	return "open"
}

// Public refuses loopback, private, link-local, multicast and unspecified addresses, so a name on
// the list cannot be pointed at the engine host or the internal network.
func public(ip net.IP) bool {
	return !(ip.IsLoopback() || ip.IsPrivate() || ip.IsLinkLocalUnicast() || ip.IsLinkLocalMulticast() ||
		ip.IsMulticast() || ip.IsUnspecified() || ip.IsInterfaceLocalMulticast())
}

func dial(host string) (net.Conn, error) {
	ctx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	addrs, err := net.DefaultResolver.LookupIPAddr(ctx, host)
	if err != nil || len(addrs) == 0 {
		return nil, errRefused("dns")
	}
	for _, a := range addrs {
		if !public(a.IP) {
			return nil, errRefused("private-address")
		}
	}
	var d net.Dialer
	return d.DialContext(ctx, "tcp", net.JoinHostPort(addrs[0].IP.String(), "443"))
}

type errRefused string

func (e errRefused) Error() string { return string(e) }

// handle serves one client. When either side ends, both connections close at once: an agent that is cancelled or
// killed never leaves an upstream stream running (#159). HTTPS clients never half-close, so nothing is lost.
func handle(conn net.Conn, allow Allowlist, dial func(string) (net.Conn, error)) {
	defer conn.Close()
	conn.SetReadDeadline(time.Now().Add(15 * time.Second))
	reader := bufio.NewReaderSize(conn, 4096)
	req, err := http.ReadRequest(reader)
	if err != nil {
		record(event{Event: "refused", Reason: "unreadable"})
		return
	}
	id := seq.Add(1)
	target := req.Host
	if req.Method == http.MethodConnect {
		target = req.RequestURI
	}
	host, port, reason := allow.Decide(req.Method, target)
	if reason != "" {
		if host == "" {
			// Plain HTTP or a malformed CONNECT: record only the host name it asked for.
			h, _, _ := net.SplitHostPort(req.Host)
			if h == "" {
				h = req.Host
			}
			host = strings.ToLower(h)
		}
		record(event{Event: "refused", ID: id, Method: req.Method, Host: host, Port: port, Decision: "deny", Reason: reason})
		io.WriteString(conn, "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
		return
	}
	upstream, err := dial(host)
	if err != nil {
		why := "dial"
		if r, ok := err.(errRefused); ok {
			why = string(r)
		}
		record(event{Event: "refused", ID: id, Method: req.Method, Host: host, Port: port, Decision: "deny", Reason: why})
		io.WriteString(conn, "HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
		return
	}
	defer upstream.Close()
	conn.SetReadDeadline(time.Time{})
	start := time.Now()
	mode := allow.Mode(host)
	record(event{Event: "open", ID: id, Method: req.Method, Host: host, Port: port, Decision: "allow", Mode: mode})
	io.WriteString(conn, "HTTP/1.1 200 Connection established\r\n\r\n")
	var up, down int64
	done := make(chan struct{}, 2)
	go func() {
		// Bytes the client already sent after the CONNECT line.
		n, _ := io.Copy(upstream, reader)
		up = n
		done <- struct{}{}
	}()
	go func() {
		n, _ := io.Copy(conn, upstream)
		down = n
		done <- struct{}{}
	}()
	<-done
	conn.Close()
	upstream.Close()
	<-done
	record(event{Event: "close", ID: id, Host: host, Port: port, Mode: mode, Up: up, Down: down, Millis: time.Since(start).Milliseconds()})
}

func main() {
	listen := flag.String("listen", ":3128", "address to listen on")
	list := flag.String("allow", "", "comma-separated host names reachable on port 443 (*.name: names below it)")
	open := flag.Bool("open", false, "also allow any public host name on port 443 (every connection is logged with its mode)")
	flag.Parse()
	allow := parseAllow(*list)
	if *open {
		allow[anyHost] = true
	}
	if len(allow) == 0 {
		os.Stderr.WriteString("egress: refusing to start with an empty allowlist\n")
		os.Exit(2)
	}
	listener, err := net.Listen("tcp", *listen)
	if err != nil {
		os.Exit(3)
	}
	names := make([]string, 0, len(allow))
	for name := range allow {
		names = append(names, name)
	}
	record(event{Event: "start", Host: strings.Join(names, ",")})
	for {
		conn, err := listener.Accept()
		if err != nil {
			continue
		}
		go handle(conn, allow, dial)
	}
}
