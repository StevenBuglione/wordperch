// The rehearsal of a secure address (#345): Tailscale's service, its relay, Let's Encrypt, and two devices of the owner,
// a phone and a TV. tools/dev/sitting-machine's test starts it in a network of its own that leads
// nowhere. There it answers under the real names, so the program from a real bundle runs unchanged and reaches nobody.
//
//	rehearsal FOLDER
//
// It writes the certificates to trust to FOLDER/trust.pem once it listens. A person's taps are visits to the links the
// program shows. What the phone sees is at 127.0.0.1:8443, the TV at 127.0.0.1:8444: whatever connects there arrives at
// port 443 of the server's name in the tailnet. 127.0.0.1:9000 tells what was asked and which way the devices took.
package main

import (
	"context"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/tls"
	"crypto/x509"
	"crypto/x509/pkix"
	"encoding/json"
	"encoding/pem"
	"errors"
	"io"
	"log"
	"math/big"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"tailscale.com/ipn/store/mem"
	"tailscale.com/net/netns"
	"tailscale.com/net/stun"
	"tailscale.com/tailcfg"
	"tailscale.com/tailcfg/nodecap"
	"tailscale.com/tsnet"
	"tailscale.com/tstest/acmetest"
	"tailscale.com/tstest/integration/testcontrol"
	"wordperch.dev/address/standin"
)

const (
	outside     = "198.51.100.10"
	tailnet     = "tail1234.ts.net"
	service     = "controlplane.tailscale.com"
	pages       = "login.tailscale.com"
	certificate = "acme-v02.api.letsencrypt.org"
	relay       = "derp.rehearsal.example"
	allows      = "/f/serve"
)

type world struct {
	control   *testcontrol.Server
	authority *acmetest.Server
	relay     http.Handler
	devices   map[string]*tsnet.Server

	mu     sync.Mutex
	taps   []string
	proofs map[string]string
}

func main() {
	if len(os.Args) != 2 {
		log.Fatal("rehearsal FOLDER")
	}
	netns.SetEnabled(false)
	w := &world{proofs: map[string]string{}, devices: map[string]*tsnet.Server{}, relay: standin.NewRelay()}
	w.authority = acmetest.New("https://" + certificate)
	w.authority.LookupTXT = func(name string) []string {
		w.mu.Lock()
		defer w.mu.Unlock()
		if proof, ok := w.proofs[name]; ok {
			return []string{proof}
		}
		return nil
	}
	w.control = &testcontrol.Server{
		ExplicitBaseURL: "https://" + pages, MagicDNSDomain: tailnet, RequireAuth: true, AllOnline: true,
		DNSConfig: &tailcfg.DNSConfig{}, DERPMap: relays(), Logf: func(string, ...any) {},
		DefaultNodeCapabilities: &tailcfg.NodeCapMap{nodecap.HTTPS: nil},
		OnSetDNS: func(asked *tailcfg.SetDNSRequest) error {
			w.mu.Lock()
			defer w.mu.Unlock()
			w.proofs[asked.Name] = asked.Value
			return nil
		},
		MaybeRejectRequest: func(r *http.Request) (int, string, string) {
			if r.URL.Path != "/machine/feature/query" {
				return 0, "", ""
			}
			var asks tailcfg.QueryFeatureRequest
			json.NewDecoder(r.Body).Decode(&asks)
			answer, _ := json.Marshal(tailcfg.QueryFeatureResponse{URL: "https://" + pages + "/f/" + asks.Feature + "?node=n1"})
			return http.StatusOK, "", string(answer)
		},
	}
	own, trusted := certificates()
	secure := &http.Server{Handler: w, ErrorLog: log.New(io.Discard, "", 0), TLSConfig: &tls.Config{Certificates: []tls.Certificate{own}},
		TLSNextProto: map[string]func(*http.Server, *tls.Conn, http.Handler){}}
	go secure.ServeTLS(listens(outside+":443"), "", "")
	go http.Serve(listens(outside+":80"), w)
	go tellsPlaces()
	for name, at := range map[string]string{"phone": "127.0.0.1:8443", "tv": "127.0.0.1:8444"} {
		w.devices[name] = &tsnet.Server{Dir: filepath.Join(os.Args[1], name), Store: new(mem.Store), Ephemeral: true, Hostname: name,
			ControlURL: "http://" + outside, UserLogf: func(string, ...any) {}}
		w.joins(w.devices[name])
		go w.carries(listens(at), w.devices[name])
	}
	http.HandleFunc("GET /", w.tells)
	told := listens("127.0.0.1:9000")
	must(os.WriteFile(filepath.Join(os.Args[1], "trust.pem"), append(trusted, w.authority.RootPEM()...), 0o600))
	must(http.Serve(told, nil))
}

func must(err error) {
	if err != nil {
		log.Fatal(err)
	}
}

func listens(at string) net.Listener {
	open, err := net.Listen("tcp", at)
	must(err)
	return open
}

func relays() *tailcfg.DERPMap {
	return &tailcfg.DERPMap{Regions: map[tailcfg.DERPRegionID]*tailcfg.DERPRegion{1: {
		RegionID: 1, RegionCode: "rehearsal", RegionName: "Rehearsal", Nodes: []*tailcfg.DERPNode{{
			Name: "1a", RegionID: 1, HostName: relay, IPv4: outside, IPv6: "none", STUNPort: 3478, DERPPort: 443, InsecureForTests: true,
		}},
	}}}
}

func certificates() (tls.Certificate, []byte) {
	made := func(what, by *x509.Certificate, of *ecdsa.PublicKey, with *ecdsa.PrivateKey) []byte {
		what.NotBefore, what.NotAfter, what.BasicConstraintsValid = time.Now().Add(-time.Hour), time.Now().AddDate(0, 1, 0), true
		signed, err := x509.CreateCertificate(rand.Reader, what, by, of, with)
		must(err)
		return signed
	}
	issuer, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	must(err)
	key, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	must(err)
	root := &x509.Certificate{SerialNumber: big.NewInt(1), Subject: pkix.Name{CommonName: "WordPerch rehearsal"}, IsCA: true, KeyUsage: x509.KeyUsageCertSign}
	first := made(root, root, &issuer.PublicKey, issuer)
	leaf := &x509.Certificate{SerialNumber: big.NewInt(2), Subject: pkix.Name{CommonName: service},
		DNSNames: []string{service, pages, certificate, relay}, ExtKeyUsage: []x509.ExtKeyUsage{x509.ExtKeyUsageServerAuth}}
	return tls.Certificate{Certificate: [][]byte{made(leaf, root, &key.PublicKey, issuer)}, PrivateKey: key},
		pem.EncodeToMemory(&pem.Block{Type: "CERTIFICATE", Bytes: first})
}

func (w *world) ServeHTTP(out http.ResponseWriter, in *http.Request) {
	host, _, _ := strings.Cut(in.Host, ":")
	switch {
	case host == certificate:
		w.authority.ServeHTTP(out, in)
	case host == relay || in.URL.Path == "/derp":
		w.relay.ServeHTTP(out, in)
	case host == pages && in.Method == http.MethodGet && (strings.HasPrefix(in.URL.Path, "/auth/") || in.URL.Path == allows):
		w.tapped(out, in)
	default:
		w.control.ServeHTTP(out, in)
	}
}

func (w *world) tapped(out http.ResponseWriter, in *http.Request) {
	if in.URL.Path == allows {
		w.control.SetDNSConfig(&tailcfg.DNSConfig{Proxied: true})
	} else if !w.control.CompleteAuth(in.URL.Path) {
		http.NotFound(out, in)
		return
	}
	w.mu.Lock()
	defer w.mu.Unlock()
	w.taps = append(w.taps, strings.Split(in.URL.Path, "/")[1])
	io.WriteString(out, "Done.\n")
}

func tellsPlaces() {
	open, err := net.ListenUDP("udp", &net.UDPAddr{IP: net.ParseIP(outside), Port: 3478})
	must(err)
	packet := make([]byte, 1500)
	for {
		length, from, err := open.ReadFromUDPAddrPort(packet)
		must(err)
		if asked, err := stun.ParseBindingRequest(packet[:length]); err == nil {
			open.WriteToUDPAddrPort(stun.Response(asked, from), from)
		}
	}
}

func (w *world) joins(device *tsnet.Server) {
	local, err := device.LocalClient()
	must(err)
	for begun := time.Now(); time.Since(begun) < time.Minute; time.Sleep(100 * time.Millisecond) {
		status, err := local.StatusWithoutPeers(context.Background())
		must(err)
		if status.AuthURL != "" {
			w.control.CompleteAuth(status.AuthURL)
		}
		if status.BackendState == "Running" {
			return
		}
	}
	log.Fatal(errors.New("a device didn't join the tailnet"))
}

func (w *world) server() string {
	for _, node := range w.control.AllNodes() {
		if name := node.Hostinfo.Hostname(); strings.HasPrefix(name, "shelf-") {
			return name + "." + tailnet
		}
	}
	return ""
}

func (w *world) carries(open net.Listener, device *tsnet.Server) {
	for {
		conn, err := open.Accept()
		must(err)
		go func() {
			defer conn.Close()
			limited, stop := context.WithTimeout(context.Background(), 20*time.Second)
			defer stop()
			there, err := device.Dial(limited, "tcp", net.JoinHostPort(w.server(), "443"))
			if err != nil {
				return
			}
			defer there.Close()
			go func() { io.Copy(there, conn); there.Close() }()
			io.Copy(conn, there)
		}()
	}
}

func (w *world) tells(out http.ResponseWriter, in *http.Request) {
	ways := map[string]string{}
	for name, device := range w.devices {
		local, err := device.LocalClient()
		must(err)
		status, err := local.Status(in.Context())
		if err != nil {
			continue
		}
		for _, peer := range status.Peer {
			if strings.HasPrefix(peer.HostName, "shelf-") {
				ways[name] = "relay"
				if peer.CurAddr != "" {
					ways[name] = "direct"
				}
			}
		}
	}
	w.mu.Lock()
	defer w.mu.Unlock()
	json.NewEncoder(out).Encode(map[string]any{"server": w.server(), "taps": w.taps, "ways": ways})
}
