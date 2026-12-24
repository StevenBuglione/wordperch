package main

import (
	"context"
	"crypto/tls"
	"crypto/x509"
	"errors"
	"net"
	"net/url"
	"os"
	"strings"
	"sync"
	"time"

	"tailscale.com/client/local"
	"tailscale.com/ipn"
	"tailscale.com/ipn/ipnstate"
	"tailscale.com/tsnet"
)

const (
	signInPage    = "https://login.tailscale.com/admin/machines"
	namesPage     = "https://login.tailscale.com/admin/dns"
	publicPage    = "https://login.tailscale.com/admin/acls"
	securePort    = 443
	freshFor      = 7 * 24 * time.Hour
	watchesEvery  = 20 * time.Second
	renewsEvery   = 24 * time.Hour
	triesAgain    = 5 * time.Minute
	limitedWait   = time.Hour
	forgetsWithin = 15 * time.Second
	warnsFor      = 14 * 24 * time.Hour
)

// place is where the outside world is. Tests point it at stand-ins; the program always uses the real one.
type place struct {
	control string
	roots   *x509.CertPool
	names   func(ctx context.Context, name string) error
	page    func(link string) bool
	look    time.Duration
	patient time.Duration
}

func realPlace() place {
	return place{
		names: func(ctx context.Context, name string) error {
			_, err := net.DefaultResolver.LookupHost(ctx, name)
			return err
		},
		page:    isTailscales,
		look:    time.Second,
		patient: 45 * time.Second,
	}
}

// isTailscales keeps a person from being sent anywhere but Tailscale's own pages.
func isTailscales(link string) bool {
	page, err := url.Parse(link)
	return err == nil && page.Scheme == "https" && page.Host == "login.tailscale.com" && page.User == nil
}

// maker brings the address up one step at a time and then watches over it. Each look asks what is true now, so it
// goes on from wherever it is after a restart, an approval or a lost connection.
type maker struct {
	place  place
	server *tsnet.Server
	local  *local.Client
	keeper *keeper
	visits *visits
	tell   func(report)
	ctx    context.Context
	stop   context.CancelFunc
	wake   chan struct{}
	done   chan struct{}

	mu    sync.Mutex
	reach reach
	renew bool

	signedIn  bool
	asked     bool
	since     time.Time
	awaySince time.Time
	until     int64
	before    int64
	listener  net.Listener
	openFor   reach
	domain    string
	issued    chan error
	certain   bool
	nextCheck time.Time
	failure   trouble
	seeks     time.Time
	proven    bool
}

func newMaker(folder string, wanted work, keeper *keeper, tell func(report), at place) (*maker, error) {
	server := &tsnet.Server{
		Dir:        folder + "/tailscale",
		Store:      keeper,
		Hostname:   wanted.Name,
		ControlURL: at.control,
		UserLogf:   func(string, ...any) {},
	}
	known := keeper.hasSignIn()
	client, err := server.LocalClient()
	if err != nil {
		return nil, err
	}
	ctx, stop := context.WithCancel(context.Background())
	m := &maker{
		place: at, server: server, local: client, keeper: keeper, tell: tell,
		visits: &visits{folder: folder, local: client},
		ctx:    ctx, stop: stop, wake: make(chan struct{}, 1), done: make(chan struct{}),
		reach: wanted.Reach, signedIn: known, since: time.Now(),
	}
	go m.watch()
	return m, nil
}

// turn takes a new choice. A person who asked for it, after a sign-in has ended, is there to sign in again.
func (m *maker) turn(to reach, asked bool) {
	m.mu.Lock()
	m.reach = to
	m.renew = m.renew || asked
	m.mu.Unlock()
	select {
	case m.wake <- struct{}{}:
	default:
	}
}

func (m *maker) wanted() (reach, bool) {
	m.mu.Lock()
	defer m.mu.Unlock()
	return m.reach, m.renew
}

func (m *maker) watch() {
	defer close(m.done)
	var last report
	for m.ctx.Err() == nil {
		now := m.look()
		if m.ctx.Err() != nil {
			return
		}
		if m.keeper.isFailing() {
			now = report{Phase: inTrouble, Trouble: notKept, Origin: now.Origin, SignedInUntil: now.SignedInUntil}
		}
		if now != last {
			m.tell(now)
			last = now
		}
		pause := m.place.look
		if now.Phase == ready {
			pause = max(pause, min(watchesEvery, 20*m.place.look))
		}
		select {
		case <-m.ctx.Done():
		case <-m.wake:
			last = report{}
		case <-time.After(pause):
		}
	}
}

func (m *maker) origin() string {
	if m.domain == "" || !m.proven {
		return ""
	}
	return "https://" + m.domain
}

func (m *maker) says(now phase) report {
	return report{Phase: now, Origin: m.origin(), SignedInUntil: m.until}
}

func (m *maker) waits(now phase, link, otherwise string) report {
	asks := m.says(now)
	asks.Link = otherwise
	if m.place.page(link) {
		asks.Link = link
	}
	m.since = time.Now()
	return asks
}

func (m *maker) fails(why trouble) report {
	wrong := m.says(inTrouble)
	wrong.Trouble = why
	return wrong
}

// settling is a step that needs nobody, until it has taken so long that Tailscale can't be reachable.
func (m *maker) settling() report {
	if time.Since(m.since) > m.place.patient {
		return m.fails(serviceUnreachable)
	}
	return m.says(starting)
}

func (m *maker) look() report {
	ctx, cancel := context.WithTimeout(m.ctx, time.Minute)
	defer cancel()
	status, err := m.local.StatusWithoutPeers(ctx)
	if err != nil {
		return m.settling()
	}
	switch status.BackendState {
	case ipn.Running.String():
	case ipn.NeedsLogin.String():
		return m.signsIn(ctx, status)
	case ipn.NeedsMachineAuth.String():
		return m.waits(approve, signInPage, signInPage)
	default:
		return m.settling()
	}
	m.signedIn = true
	m.until = 0
	if status.Self.KeyExpiry != nil {
		m.until = status.Self.KeyExpiry.Unix()
	}
	if asks := m.early(ctx, status); asks != nil {
		return *asks
	}
	if status.Self.Online {
		m.awaySince = time.Time{}
	} else if m.awaySince.IsZero() {
		m.awaySince = time.Now()
	} else if time.Since(m.awaySince) > m.place.patient {
		return m.fails(serviceUnreachable)
	}
	return m.opens(ctx, status)
}

func (m *maker) signsIn(ctx context.Context, status *ipnstate.Status) report {
	_, renews := m.wanted()
	if m.signedIn && !renews {
		if m.until > time.Now().Unix() {
			return m.fails(deviceRemoved)
		}
		return m.fails(signInEnded)
	}
	if status.AuthURL != "" {
		return m.waits(signIn, status.AuthURL, signInPage)
	}
	if !m.asked {
		m.asked = m.local.StartLoginInteractive(ctx) == nil
		m.since, m.before = time.Now(), m.until
	}
	return m.settling()
}

// early lets a person who asks sign in again in the last days of a sign-in. The address goes on working meanwhile.
func (m *maker) early(ctx context.Context, status *ipnstate.Status) *report {
	_, renews := m.wanted()
	ending := m.until != 0 && time.Until(time.Unix(m.until, 0)) < warnsFor
	renewed := m.asked && m.until > m.before
	unanswered := m.asked && status.AuthURL == "" && time.Since(m.since) > m.place.patient
	if !renews || !ending || renewed || unanswered {
		m.asked = false
		m.mu.Lock()
		m.renew = false
		m.mu.Unlock()
		return nil
	}
	asks := m.signsIn(ctx, status)
	return &asks
}

// approval asks Tailscale which page turns a feature on. It is the one Tailscale's own command would show.
func (m *maker) approval(ctx context.Context, now phase, feature, otherwise string) report {
	link := ""
	if found, err := m.local.QueryFeature(ctx, feature); err == nil {
		link = found.URL
	}
	return m.waits(now, link, otherwise)
}

func (m *maker) opens(ctx context.Context, status *ipnstate.Status) report {
	if status.CurrentTailnet == nil || !status.CurrentTailnet.MagicDNSEnabled || len(status.CertDomains) == 0 {
		return m.approval(ctx, approve, "serve", namesPage)
	}
	to, _ := m.wanted()
	if to == public && ipn.CheckFunnelAccess(securePort, status.Self) != nil {
		return m.approval(ctx, approvePublic, "funnel", publicPage)
	}
	if domain := ownName(status); domain != m.domain {
		m.closeListener()
		m.domain, m.certain, m.proven = domain, false, false
		m.nextCheck = time.Time{}
	}
	if m.listener == nil || m.openFor != to {
		m.closeListener()
		if err := m.listen(to); err != nil {
			return m.settling()
		}
	}
	if wrong := m.certifies(); wrong != nil {
		return *wrong
	}
	return m.proves(ctx, to)
}

func ownName(status *ipnstate.Status) string {
	own := strings.TrimSuffix(status.Self.DNSName, ".")
	for _, domain := range status.CertDomains {
		if domain == own {
			return own
		}
	}
	return status.CertDomains[0]
}

func (m *maker) closeListener() {
	if m.listener != nil {
		m.listener.Close()
		m.listener = nil
	}
}

func (m *maker) listen(to reach) error {
	domain := m.domain
	secure := &tls.Config{
		MinVersion: tls.VersionTLS12,
		NextProtos: []string{"http/1.1"},
		GetCertificate: func(asks *tls.ClientHelloInfo) (*tls.Certificate, error) {
			if !strings.EqualFold(asks.ServerName, domain) {
				return nil, errors.New("another name")
			}
			return m.local.GetCertificate(asks)
		},
	}
	var listener net.Listener
	var err error
	if to == public {
		listener, err = m.server.ListenFunnel("tcp", ":443", tsnet.FunnelTLSConfig(secure))
	} else if listener, err = m.server.Listen("tcp", ":443"); err == nil {
		listener = tls.NewListener(listener, secure)
	}
	if err != nil {
		return err
	}
	m.listener, m.openFor, m.seeks = listener, to, time.Time{}
	go m.visits.serve(listener)
	return nil
}

// certifies gets the certificate the first time and has it renewed later. Making one can take minutes, so it goes on
// beside the watching. A renewal that fails is told only when the certificate in use is about to end.
func (m *maker) certifies() *report {
	if m.issued == nil && time.Now().After(m.nextCheck) {
		m.issued = make(chan error, 1)
		go func(done chan<- error, domain string) {
			ctx, cancel := context.WithTimeout(m.ctx, 4*m.place.patient)
			defer cancel()
			_, _, err := m.local.CertPairWithValidity(ctx, domain, freshFor)
			done <- err
		}(m.issued, m.domain)
	}
	if m.issued != nil {
		select {
		case err := <-m.issued:
			m.issued = nil
			m.settles(err)
		default:
		}
	}
	if m.failure != "" {
		wrong := m.fails(m.failure)
		return &wrong
	}
	if !m.certain {
		going := m.says(certificate)
		return &going
	}
	return nil
}

func (m *maker) settles(err error) {
	if err == nil {
		m.certain, m.failure = true, ""
		m.nextCheck = time.Now().Add(renewsEvery)
		return
	}
	m.failure = certificateFailed
	m.nextCheck = time.Now().Add(max(triesAgain/300, min(triesAgain, 300*m.place.look)))
	if wait, limited := local.RateLimitRetryAfter(err); limited {
		m.failure = certificateLimited
		m.nextCheck = time.Now().Add(max(wait, limitedWait))
	}
}

// proves visits the address the way a phone would before anyone is sent there: with the certificate checked, and for a
// public address with a name the internet already knows.
func (m *maker) proves(ctx context.Context, to reach) report {
	if m.proven && !m.seeks.IsZero() {
		return m.says(ready)
	}
	if m.seeks.IsZero() {
		m.seeks = time.Now()
	}
	if err := m.greets(ctx); err != nil {
		if time.Since(m.seeks) > m.place.patient {
			return m.fails(certificateFailed)
		}
		return m.says(checking)
	}
	if to == public {
		if err := m.place.names(ctx, m.domain); err != nil {
			if time.Since(m.seeks) > 15*m.place.patient {
				return m.fails(nameNotFound)
			}
			return m.says(checking)
		}
	}
	m.proven = true
	return m.says(ready)
}

func (m *maker) greets(ctx context.Context) error {
	here, there := net.Pipe()
	defer here.Close()
	defer there.Close()
	serves := tls.Server(there, &tls.Config{GetCertificate: m.local.GetCertificate})
	go serves.HandshakeContext(ctx)
	visits := tls.Client(here, &tls.Config{ServerName: m.domain, RootCAs: m.place.roots})
	return visits.HandshakeContext(ctx)
}

// close ends the address. Forgetting also signs this device out, so nothing of it is left in the person's tailnet.
func (m *maker) close(forget bool) {
	m.stop()
	<-m.done
	m.closeListener()
	if forget {
		ctx, cancel := context.WithTimeout(context.Background(), forgetsWithin)
		m.local.Logout(ctx)
		cancel()
	}
	m.server.Close()
	if forget {
		os.RemoveAll(m.server.Dir)
	}
}
