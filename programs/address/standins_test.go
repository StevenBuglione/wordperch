package main

import (
	"bufio"
	"context"
	"crypto/x509"
	"encoding/json"
	"errors"
	"io"
	"log"
	"maps"
	"net"
	"net/http"
	"net/http/httptest"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"tailscale.com/envknob"
	"tailscale.com/net/netns"
	"tailscale.com/tailcfg"
	"tailscale.com/tailcfg/nodecap"
	"tailscale.com/tstest/acmetest"
	"tailscale.com/tstest/integration/testcontrol"
	"tailscale.com/types/key"
)

const (
	tailnet = "tail1234.ts.net"
	shelf   = "shelf-k4mq"
	host    = shelf + "." + tailnet
	origin  = "https://" + host
)

var (
	authority *acmetest.Server
	refuses   atomic.Int32
	roots     *x509.CertPool
)

// Everything here is a stand-in on this computer: Tailscale's service, its relay, the certificate authority and the
// WordPerch server. No name is looked up and nothing leaves the machine.
func TestMain(m *testing.M) {
	netns.SetEnabled(false)
	log.SetOutput(io.Discard)
	folder, err := os.MkdirTemp("", "address-test")
	if err != nil {
		panic(err)
	}
	issues := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if status := int(refuses.Load()); status != 0 && strings.Contains(r.URL.Path, "order") {
			w.Header().Set("Content-Type", "application/problem+json")
			w.WriteHeader(status)
			kind := "serverInternal"
			if status == http.StatusTooManyRequests {
				kind = "rateLimited"
			}
			io.WriteString(w, `{"type":"urn:ietf:params:acme:error:`+kind+`","detail":"stand-in"}`)
			return
		}
		authority.ServeHTTP(w, r)
	}))
	authority = acmetest.New(issues.URL)
	authority.LookupTXT = func(string) []string { return []string{"any"} }
	trusted := filepath.Join(folder, "roots.pem")
	os.WriteFile(trusted, authority.RootPEM(), 0o600)
	os.Setenv("SSL_CERT_FILE", trusted)
	os.Setenv("SSL_CERT_DIR", folder)
	envknob.Setenv("TS_DEBUG_ACME_DIRECTORY_URL", authority.DirectoryURL())
	roots = x509.NewCertPool()
	roots.AddCert(authority.Root())
	code := m.Run()
	issues.Close()
	os.RemoveAll(folder)
	os.Exit(code)
}

type tailscale struct {
	*testcontrol.Server
	url    string
	asked  sync.Map
	online atomic.Bool
}

func standIn(t *testing.T) *tailscale {
	control := &tailscale{Server: &testcontrol.Server{
		DERPMap:                 relays(t),
		DNSConfig:               &tailcfg.DNSConfig{Proxied: true},
		MagicDNSDomain:          tailnet,
		RequireAuth:             true,
		DefaultNodeCapabilities: &tailcfg.NodeCapMap{nodecap.HTTPS: nil},
		Logf:                    func(string, ...any) {},
	}}
	control.online.Store(true)
	control.MaybeRejectRequest = func(r *http.Request) (int, string, string) {
		if r.URL.Path != "/machine/feature/query" {
			return 0, "", ""
		}
		var asks tailcfg.QueryFeatureRequest
		json.NewDecoder(r.Body).Decode(&asks)
		control.asked.Store(asks.Feature, true)
		answer, _ := json.Marshal(tailcfg.QueryFeatureResponse{URL: "https://login.tailscale.com/f/" + asks.Feature + "?node=n1"})
		return http.StatusOK, "", string(answer)
	}
	web := httptest.NewUnstartedServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if !control.online.Load() {
			http.Error(w, "away", http.StatusBadGateway)
			return
		}
		control.ServeHTTP(w, r)
	}))
	control.HTTPTestServer = web
	web.Start()
	t.Cleanup(func() { web.CloseClientConnections(); web.Close() })
	control.url = web.URL
	return control
}

func (c *tailscale) at() place {
	return place{
		control: c.url, roots: roots, look: 50 * time.Millisecond, patient: 3 * time.Second,
		names: func(context.Context, string) error { return nil },
		page:  func(link string) bool { return strings.HasPrefix(link, c.url) || isTailscales(link) },
	}
}

func (c *tailscale) allowPublic(node key.NodePublic) {
	c.SetNodeCapMap(node, tailcfg.NodeCapMap{
		nodecap.HTTPS: nil, nodecap.Funnel: nil,
		"https://tailscale.com/cap/funnel-ports?ports=443,8443": nil,
	})
}

// wordPerch stands in for the server: it keeps what it is given and answers visitors.
type wordPerch struct {
	t        *testing.T
	folder   string
	mu       sync.Mutex
	program  net.Conn
	open     net.Listener
	reach    *reach
	state    map[string]string
	reports  []report
	visitors []string
	refuses  bool
}

func newWordPerch(t *testing.T, to reach) *wordPerch {
	w := &wordPerch{t: t, folder: t.TempDir(), reach: &to, state: map[string]string{}}
	w.starts()
	t.Cleanup(w.stops)
	visits, err := net.Listen("unix", filepath.Join(w.folder, visitorSocket))
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { visits.Close() })
	go http.Serve(introduced{visits, w}, http.HandlerFunc(func(out http.ResponseWriter, in *http.Request) {
		io.WriteString(out, in.Host+" "+in.URL.Path)
	}))
	return w
}

type introduced struct {
	net.Listener
	w *wordPerch
}

func (i introduced) Accept() (net.Conn, error) {
	conn, err := i.Listener.Accept()
	if err != nil {
		return nil, err
	}
	var length [2]byte
	io.ReadFull(conn, length[:])
	visitor := make([]byte, int(length[0])<<8|int(length[1]))
	io.ReadFull(conn, visitor)
	i.w.mu.Lock()
	i.w.visitors = append(i.w.visitors, string(visitor))
	i.w.mu.Unlock()
	return conn, nil
}

func (w *wordPerch) starts() {
	open, err := net.Listen("unix", filepath.Join(w.folder, programSocket))
	if err != nil {
		w.t.Fatal(err)
	}
	w.mu.Lock()
	w.open = open
	w.mu.Unlock()
	go func() {
		for {
			conn, err := open.Accept()
			if err != nil {
				return
			}
			w.talk(conn)
		}
	}()
}

func (w *wordPerch) stops() {
	w.mu.Lock()
	defer w.mu.Unlock()
	w.open.Close()
	if w.program != nil {
		w.program.Close()
	}
	w.program = nil
}

func (w *wordPerch) says(conn net.Conn, what map[string]any) {
	line, _ := json.Marshal(what)
	conn.Write(append(line, '\n'))
}

func (w *wordPerch) work(conn net.Conn) {
	if w.reach == nil {
		w.says(conn, map[string]any{"stop": map[string]any{"forget": true}})
		return
	}
	w.says(conn, map[string]any{"work": map[string]any{"reach": *w.reach, "name": shelf, "state": w.state}})
}

func (w *wordPerch) turns(to *reach) {
	w.mu.Lock()
	defer w.mu.Unlock()
	w.reach = to
	if to == nil {
		clear(w.state)
	}
	w.work(w.program)
}

func (w *wordPerch) talk(conn net.Conn) {
	lines := bufio.NewScanner(conn)
	lines.Buffer(nil, longestLine)
	for lines.Scan() {
		var heard said
		if json.Unmarshal(lines.Bytes(), &heard) != nil {
			w.t.Errorf("unreadable: %s", lines.Text())
			return
		}
		w.mu.Lock()
		switch {
		case heard.Hello != nil:
			w.program = conn
			w.work(conn)
		case heard.Now != nil:
			w.reports = append(w.reports, *heard.Now)
		case heard.Keep != nil && w.refuses:
			w.says(conn, map[string]any{"refused": "notKept"})
		case heard.Keep != nil:
			if heard.Keep.Value == nil {
				delete(w.state, heard.Keep.Name)
			} else {
				w.state[heard.Keep.Name] = *heard.Keep.Value
			}
			w.says(conn, map[string]any{"kept": map[string]any{"name": heard.Keep.Name}})
		}
		w.mu.Unlock()
	}
}

func (w *wordPerch) kept() map[string]string {
	w.mu.Lock()
	defer w.mu.Unlock()
	return maps.Clone(w.state)
}

func (w *wordPerch) last() report {
	w.mu.Lock()
	defer w.mu.Unlock()
	if len(w.reports) == 0 {
		return report{}
	}
	return w.reports[len(w.reports)-1]
}

func (w *wordPerch) phases() []phase {
	w.mu.Lock()
	defer w.mu.Unlock()
	var all []phase
	for _, one := range w.reports {
		if len(all) == 0 || all[len(all)-1] != one.Phase {
			all = append(all, one.Phase)
		}
	}
	return all
}

func (w *wordPerch) until(what phase) report {
	w.t.Helper()
	var last report
	eventually(w.t, string(what), func() error {
		if last = w.last(); last.Phase != what {
			return errors.New("still " + string(last.Phase) + " " + string(last.Trouble))
		}
		return nil
	})
	return last
}

func (w *wordPerch) troubled(why trouble) report {
	w.t.Helper()
	var last report
	eventually(w.t, string(why), func() error {
		if last = w.last(); last.Trouble != why {
			return errors.New("still " + string(last.Phase) + " " + string(last.Trouble))
		}
		return nil
	})
	return last
}

func eventually(t *testing.T, what string, check func() error) {
	t.Helper()
	var err error
	for begun := time.Now(); time.Since(begun) < time.Minute; time.Sleep(20 * time.Millisecond) {
		if err = check(); err == nil {
			return
		}
	}
	t.Fatalf("waited too long for %s: %v", what, err)
}

type program struct {
	ends chan os.Signal
	code chan int
}

func runs(t *testing.T, w *wordPerch, at place) *program {
	p := &program{ends: make(chan os.Signal, 1), code: make(chan int, 1)}
	go func() { p.code <- run(w.folder, at, p.ends) }()
	t.Cleanup(func() { p.stops(t) })
	return p
}

func (p *program) stops(t *testing.T) int {
	select {
	case p.ends <- os.Interrupt:
	default:
	}
	return p.ended(t)
}

func (p *program) ended(t *testing.T) int {
	t.Helper()
	select {
	case code := <-p.code:
		p.code <- code
		return code
	case <-time.After(time.Minute):
		t.Error("the program didn't end")
		return -1
	}
}

// signs in as the person would, on the page the program sent them to.
func (c *tailscale) signsIn(t *testing.T, w *wordPerch) {
	t.Helper()
	if link := w.until(signIn).Link; !c.CompleteAuth(link) {
		t.Fatalf("nobody can sign in at %s", link)
	}
}
