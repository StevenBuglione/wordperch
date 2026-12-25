package main

import (
	"bufio"
	"context"
	"crypto/tls"
	"errors"
	"io"
	"io/fs"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"tailscale.com/ipn/store/mem"
	"tailscale.com/tailcfg"
	"tailscale.com/tsnet"
	"tailscale.com/types/key"
)

func (c *tailscale) joins(t *testing.T, name string) *tsnet.Server {
	t.Helper()
	guest := &tsnet.Server{Dir: t.TempDir(), Store: new(mem.Store), Ephemeral: true, Hostname: name, ControlURL: c.url, UserLogf: func(string, ...any) {}}
	t.Cleanup(func() { guest.Close() })
	local, err := guest.LocalClient()
	if err != nil {
		t.Fatal(err)
	}
	eventually(t, name, func() error {
		status, err := local.StatusWithoutPeers(t.Context())
		if err != nil {
			return err
		}
		if status.AuthURL != "" {
			c.CompleteAuth(status.AuthURL)
		}
		if status.BackendState != "Running" {
			return errors.New(status.BackendState)
		}
		return nil
	})
	return guest
}

func (c *tailscale) ends(when time.Time) {
	for _, node := range c.AllNodes() {
		node.KeyExpiry = when
		c.UpdateNode(node)
	}
}

func fetches(t *testing.T, dial func(ctx context.Context, network, address string) (net.Conn, error)) string {
	t.Helper()
	client := &http.Client{Timeout: 20 * time.Second, Transport: &http.Transport{
		DialContext: dial, TLSClientConfig: &tls.Config{RootCAs: roots},
	}}
	body := ""
	eventually(t, "a visit", func() error {
		answer, err := client.Get(origin + "/reader/")
		if err != nil {
			return err
		}
		defer answer.Body.Close()
		text, err := io.ReadAll(answer.Body)
		if body = string(text); err != nil || answer.StatusCode != http.StatusOK {
			return errors.New(answer.Status + body)
		}
		return nil
	})
	return body
}

func (w *wordPerch) lastVisitor() string {
	w.mu.Lock()
	defer w.mu.Unlock()
	if len(w.visitors) == 0 {
		return ""
	}
	return w.visitors[len(w.visitors)-1]
}

func (c *tailscale) shelf(t *testing.T) *tailcfg.Node {
	t.Helper()
	for _, node := range c.AllNodes() {
		if node.Hostinfo.Hostname() == shelf {
			return node
		}
	}
	t.Fatal("the server isn't in the tailnet")
	return nil
}

func TestAPrivateAddressIsMadeStepByStepAndAnswersTheOwnersDevices(t *testing.T) {
	control := standIn(t)
	names := control.DNSConfig
	control.SetDNSConfig(nil)
	w := newWordPerch(t, private)
	runs(t, w, control.at())
	control.signsIn(t, w)
	if asks := w.until(approve); asks.Link != "https://login.tailscale.com/f/serve?node=n1" {
		t.Fatalf("sent to %q", asks.Link)
	}
	control.SetDNSConfig(names)
	if now := w.until(ready); now.Origin != origin {
		t.Fatalf("ready at %q", now.Origin)
	}
	order := []phase{starting, signIn, approve, certificate, checking, ready}
	seen := w.phases()
	at := 0
	for _, one := range seen {
		next := slices.Index(order, one)
		if next < at && one != starting {
			t.Fatalf("went back: %v", seen)
		}
		at = max(at, next)
	}

	phone := control.joins(t, "phone")
	if body := fetches(t, phone.Dial); body != host+" /reader/" {
		t.Fatalf("got %q", body)
	}
	who := w.lastVisitor()
	if !strings.HasPrefix(who, `{"tailnet":{"id":"`) || !strings.Contains(who, `"name":"phone","tagged":false,"shared":false,"owner":{"id":`) {
		t.Fatalf("introduced as %s", who)
	}
}

func TestTheSignInIsHeldByTheServerAndOutlivesTheProgram(t *testing.T) {
	control := standIn(t)
	w := newWordPerch(t, private)
	first := runs(t, w, control.at())
	control.signsIn(t, w)
	w.until(ready)
	if code := first.stops(t); code != 0 {
		t.Fatalf("ended with %d", code)
	}
	kept := w.kept()
	if len(kept) == 0 {
		t.Fatal("nothing was kept")
	}
	filepath.WalkDir(w.folder, func(path string, entry fs.DirEntry, err error) error {
		if err != nil || !entry.Type().IsRegular() {
			return nil
		}
		text, _ := os.ReadFile(path)
		for name := range kept {
			if strings.Contains(string(text), name) {
				t.Errorf("%s holds the sign-in", path)
			}
		}
		if info, _ := entry.Info(); info.Mode().Perm()&0o077 != 0 && filepath.Ext(path) != ".crt" {
			t.Errorf("%s can be read by others", path)
		}
		return nil
	})

	w.mu.Lock()
	w.reports = nil
	w.mu.Unlock()
	runs(t, w, control.at())
	w.until(ready)
	if slices.Contains(w.phases(), signIn) {
		t.Fatal("asked to sign in again")
	}
}

func TestTheAddressStaysUpWhileTheServerRestarts(t *testing.T) {
	control := standIn(t)
	w := newWordPerch(t, private)
	runs(t, w, control.at())
	control.signsIn(t, w)
	w.until(ready)
	w.stops()
	w.mu.Lock()
	w.reports = nil
	w.state = map[string]string{"left over": "bGVmdA=="}
	w.mu.Unlock()
	w.starts()
	w.until(ready)
	eventually(t, "the sign-in to be handed over again", func() error {
		kept := w.kept()
		if _, stale := kept["left over"]; stale || len(kept) == 0 {
			return errors.New("not yet")
		}
		return nil
	})
	if phases := w.phases(); len(phases) != 1 {
		t.Fatalf("started over: %v", phases)
	}
}

func TestAPublicAddressNeedsItsOwnApprovalAndSaysWhoComesFromTheInternet(t *testing.T) {
	control := standIn(t)
	w := newWordPerch(t, public)
	at := control.at()
	known := make(chan struct{})
	at.names = func(context.Context, string) error {
		select {
		case <-known:
			return nil
		default:
			return errors.New("not yet")
		}
	}
	runs(t, w, at)
	control.signsIn(t, w)
	if asks := w.until(approvePublic); asks.Link != "https://login.tailscale.com/f/funnel?node=n1" {
		t.Fatalf("sent to %q", asks.Link)
	}
	own := control.shelf(t)
	control.allowPublic(own.Key)
	w.until(checking)
	close(known)
	w.until(ready)

	entrance := control.joins(t, "entrance")
	var theirs key.NodePublic
	for _, node := range control.AllNodes() {
		if node.Hostinfo.Hostname() == "entrance" {
			theirs = node.Key
		}
	}
	control.SetUnsignedPeerAPIOnly(theirs, true)
	through := func(ctx context.Context, _, address string) (net.Conn, error) {
		return enters(ctx, entrance, address)
	}
	if body := fetches(t, through); body != host+" /reader/" {
		t.Fatalf("got %q", body)
	}
	if who := w.lastVisitor(); who != `"internet"` {
		t.Fatalf("introduced as %s", who)
	}
	only := private
	w.turns(&only)
	eventually(t, "the public door to close", func() error {
		conn, err := through(t.Context(), "tcp", host+":443")
		if err != nil {
			return nil
		}
		defer conn.Close()
		if tls.Client(conn, &tls.Config{ServerName: host, RootCAs: roots}).HandshakeContext(t.Context()) == nil {
			return errors.New("still open")
		}
		return nil
	})
	w.until(ready)
}

type read struct {
	net.Conn
	from *bufio.Reader
}

func (r read) Read(into []byte) (int, error) { return r.from.Read(into) }

// enters comes in the way Tailscale's Funnel does, through a relay that names the visitor's own address.
func enters(ctx context.Context, by *tsnet.Server, target string) (net.Conn, error) {
	local, err := by.LocalClient()
	if err != nil {
		return nil, err
	}
	status, err := local.Status(ctx)
	if err != nil {
		return nil, err
	}
	door := ""
	for _, peer := range status.Peer {
		if peer.HostName == shelf && len(peer.PeerAPIURL) > 0 {
			door = strings.TrimPrefix(peer.PeerAPIURL[0], "http://")
		}
	}
	if door == "" {
		return nil, errors.New("the server isn't there yet")
	}
	conn, err := by.Dial(ctx, "tcp", door)
	if err != nil {
		return nil, err
	}
	io.WriteString(conn, "POST /v0/ingress HTTP/1.1\r\nHost: "+door+"\r\nTailscale-Ingress-Src: 203.0.113.7:4321\r\nTailscale-Ingress-Target: "+target+"\r\n\r\n")
	from := bufio.NewReader(conn)
	answer, err := http.ReadResponse(from, nil)
	if err != nil {
		conn.Close()
		return nil, err
	}
	if answer.StatusCode != http.StatusSwitchingProtocols {
		conn.Close()
		return nil, errors.New(answer.Status)
	}
	return read{conn, from}, nil
}

func TestAnEndedSignInIsToldAndRenewedOnlyWhenSomeoneAsks(t *testing.T) {
	control := standIn(t)
	w := newWordPerch(t, private)
	runs(t, w, control.at())
	control.signsIn(t, w)
	w.until(ready)
	control.ends(time.Now().Add(-time.Minute))
	if now := w.troubled(signInEnded); now.Origin != origin || now.Link != "" {
		t.Fatalf("told %+v", now)
	}
	again := private
	w.turns(&again)
	w.until(signIn)
	until := time.Now().Add(180 * 24 * time.Hour).Truncate(time.Second)
	control.ends(until)
	control.signsIn(t, w)
	if now := w.until(ready); now.Origin != origin || now.SignedInUntil != until.Unix() {
		t.Fatalf("came back as %+v", now)
	}
}

func TestSomeoneCanSignInAgainBeforeTheSignInEnds(t *testing.T) {
	control := standIn(t)
	w := newWordPerch(t, private)
	runs(t, w, control.at())
	control.signsIn(t, w)
	w.until(ready)
	soon := time.Now().Add(3 * 24 * time.Hour).Truncate(time.Second)
	control.ends(soon)
	eventually(t, "the end is known", func() error {
		if w.last().SignedInUntil != soon.Unix() {
			return errors.New("not yet")
		}
		return nil
	})
	again := private
	w.turns(&again)
	first := w.until(signIn)
	if first.Origin != origin {
		t.Fatalf("the address stopped for a new sign-in: %+v", first)
	}
	for _, node := range control.AllNodes() {
		if node.KeyExpiry.IsZero() || !node.KeyExpiry.Equal(soon) {
			t.Fatalf("the old sign-in was given up early: %v", node.KeyExpiry)
		}
	}
	control.signsIn(t, w)
	later := time.Now().Add(180 * 24 * time.Hour).Truncate(time.Second)
	eventually(t, "the new sign-in", func() error {
		control.ends(later)
		if now := w.last(); now.Phase != ready || now.SignedInUntil != later.Unix() {
			return errors.New(string(now.Phase))
		}
		return nil
	})
}

func TestTailscaleBeingAwayIsToldAndPassesByItself(t *testing.T) {
	control := standIn(t)
	control.online.Store(false)
	w := newWordPerch(t, private)
	runs(t, w, control.at())
	w.troubled(serviceUnreachable)
	control.online.Store(true)
	control.signsIn(t, w)
	w.until(ready)
}

func TestACertificateThatIsRefusedSaysWhy(t *testing.T) {
	for status, why := range map[int32]trouble{
		http.StatusTooManyRequests:     certificateLimited,
		http.StatusInternalServerError: certificateFailed,
	} {
		t.Run(string(why), func(t *testing.T) {
			refuses.Store(status)
			defer refuses.Store(0)
			control := standIn(t)
			w := newWordPerch(t, private)
			runs(t, w, control.at())
			control.signsIn(t, w)
			w.troubled(why)
		})
	}
}

func TestTurningItOffSignsTheDeviceOutAndLeavesNothing(t *testing.T) {
	control := standIn(t)
	w := newWordPerch(t, private)
	p := runs(t, w, control.at())
	control.signsIn(t, w)
	w.until(ready)
	before := control.NumRegisterRequests()
	w.turns(nil)
	if code := p.ended(t); code != 0 {
		t.Fatalf("ended with %d", code)
	}
	if control.NumRegisterRequests() == before {
		t.Error("Tailscale wasn't told")
	}
	if _, err := os.Stat(filepath.Join(w.folder, "tailscale")); !os.IsNotExist(err) {
		t.Errorf("files were left: %v", err)
	}
}

func TestAServerThatCannotKeepTheSignInIsTold(t *testing.T) {
	control := standIn(t)
	w := newWordPerch(t, private)
	w.refuses = true
	runs(t, w, control.at())
	w.troubled(notKept)
}

func TestAPersonIsOnlySentToTailscale(t *testing.T) {
	if !isTailscales("https://login.tailscale.com/a/1b2c") {
		t.Error("the sign-in page was refused")
	}
	for _, other := range []string{"", "http://login.tailscale.com/a", "https://login.tailscale.com.example/a", "https://x@login.tailscale.com/a", "https://login.tailscale.com:8443/a", "javascript:alert(1)"} {
		if isTailscales(other) {
			t.Errorf("%q was let through", other)
		}
	}
}

func TestOneVisitorCannotTakeEveryPlace(t *testing.T) {
	v := &visits{}
	one, _ := (&net.TCPAddr{IP: net.IPv4(203, 0, 113, 7)}).AddrPort().Addr().Unmap(), 0
	for range mostFromOne {
		if !v.enter(one) {
			t.Fatal("refused too soon")
		}
	}
	if v.enter(one) {
		t.Fatal("let in too many")
	}
	if !v.enter(one.Next()) {
		t.Fatal("refused someone else")
	}
	v.leave(one)
	if !v.enter(one) {
		t.Fatal("a place that is free again was refused")
	}
	head, body, _ := strings.Cut(serverIsAway, "\r\n\r\n")
	if answer, err := http.ReadResponse(bufio.NewReader(strings.NewReader(serverIsAway)), nil); err != nil || answer.ContentLength != int64(len(body)) {
		t.Errorf("the answer while the server is away doesn't add up: %s", head)
	}
}
