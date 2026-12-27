// Command vendorstub stands in for Anthropic, OpenAI and OpenRouter while a recipe for an AI program is qualified
// (#307). The program under test runs in WordPerch's real sandbox, on a network whose only way out is this process. It
// is the HTTPS proxy the program is given, and it answers every CONNECT itself with a certificate from an authority
// made for this one run. Nothing it receives leaves the machine, and it holds no account.
//
//	vendorstub ca FOLDER                          write a throwaway authority: ca.pem and ca-key.pem
//	vendorstub seed                               write the files in the JSON object on standard input to /profile
//	vendorstub serve -mode answer|tool|endless|late ...   be the vendors, logging one JSON line per request
//
// In `tool` mode the model first asks for a tool that reads files. A log line says whether a request held any of the
// `-canary` values, so a program that ran the tool, or sent something it should never see, is caught. A line never
// holds the request itself.
//
// In `endless` mode an answer begins and never ends, and a line says when the program hung up. In `late` mode an answer
// takes a minute, so whatever a program does while it waits has time to happen.
package main

import (
	"bufio"
	"bytes"
	"crypto/ecdsa"
	"crypto/elliptic"
	"crypto/rand"
	"crypto/tls"
	"crypto/x509"
	"crypto/x509/pkix"
	"encoding/json"
	"encoding/pem"
	"flag"
	"fmt"
	"io"
	"math/big"
	"net"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"
)

const (
	limit   = 8 << 20
	profile = "/profile"
)

type authority struct {
	cert *x509.Certificate
	key  *ecdsa.PrivateKey
}

func serial() *big.Int {
	n, err := rand.Int(rand.Reader, new(big.Int).Lsh(big.NewInt(1), 120))
	if err != nil {
		panic(err)
	}
	return n
}

func writeAuthority(folder string) error {
	key, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		return err
	}
	template := &x509.Certificate{
		SerialNumber: serial(), Subject: pkix.Name{CommonName: "WordPerch recipe qualification"},
		NotBefore: time.Now().Add(-time.Hour), NotAfter: time.Now().Add(24 * time.Hour),
		IsCA: true, BasicConstraintsValid: true, KeyUsage: x509.KeyUsageCertSign,
	}
	cert, err := x509.CreateCertificate(rand.Reader, template, template, key.Public(), key)
	if err != nil {
		return err
	}
	der, err := x509.MarshalPKCS8PrivateKey(key)
	if err != nil {
		return err
	}
	for name, block := range map[string]*pem.Block{
		"ca.pem":     {Type: "CERTIFICATE", Bytes: cert},
		"ca-key.pem": {Type: "PRIVATE KEY", Bytes: der},
	} {
		if err := os.WriteFile(filepath.Join(folder, name), pem.EncodeToMemory(block), 0o600); err != nil {
			return err
		}
	}
	return nil
}

func readAuthority(folder string) (*authority, error) {
	pair, err := tls.LoadX509KeyPair(filepath.Join(folder, "ca.pem"), filepath.Join(folder, "ca-key.pem"))
	if err != nil {
		return nil, err
	}
	cert, err := x509.ParseCertificate(pair.Certificate[0])
	if err != nil {
		return nil, err
	}
	key, ok := pair.PrivateKey.(*ecdsa.PrivateKey)
	if !ok {
		return nil, fmt.Errorf("the authority's key is not ECDSA")
	}
	return &authority{cert, key}, nil
}

func (a *authority) leaf(host string) (*tls.Certificate, error) {
	key, err := ecdsa.GenerateKey(elliptic.P256(), rand.Reader)
	if err != nil {
		return nil, err
	}
	template := &x509.Certificate{
		SerialNumber: serial(), Subject: pkix.Name{CommonName: host}, DNSNames: []string{host},
		NotBefore: a.cert.NotBefore, NotAfter: a.cert.NotAfter,
		KeyUsage: x509.KeyUsageDigitalSignature, ExtKeyUsage: []x509.ExtKeyUsage{x509.ExtKeyUsageServerAuth},
	}
	der, err := x509.CreateCertificate(rand.Reader, template, a.cert, key.Public(), a.key)
	if err != nil {
		return nil, err
	}
	return &tls.Certificate{Certificate: [][]byte{der}, PrivateKey: key}, nil
}

type server struct {
	authority *authority
	vendor    vendor
	canaries  []string
	wait      time.Duration
	mu        sync.Mutex
	out       io.Writer
}

func (s *server) log(line map[string]any) {
	data, _ := json.Marshal(line)
	s.mu.Lock()
	defer s.mu.Unlock()
	fmt.Fprintf(s.out, "%s\n", data)
}

func (s *server) holdsCanary(request *http.Request, body []byte) bool {
	var head bytes.Buffer
	fmt.Fprintf(&head, "%s\n", request.URL)
	for name, values := range request.Header {
		if name != "Authorization" {
			fmt.Fprintf(&head, "%s: %s\n", name, strings.Join(values, ", "))
		}
	}
	for _, canary := range s.canaries {
		if canary != "" && (bytes.Contains(body, []byte(canary)) || bytes.Contains(head.Bytes(), []byte(canary))) {
			return true
		}
	}
	return false
}

// keepWaiting begins an answer and holds it until the time is over or the program hangs up.
func (s *server) keepWaiting(w http.ResponseWriter, r *http.Request, host string, body []byte) {
	var asked struct{ Stream bool }
	if _ = json.Unmarshal(body, &asked); asked.Stream {
		w.Header().Set("Content-Type", "text/event-stream")
		_, _ = io.WriteString(w, ": thinking\n\n")
		_ = http.NewResponseController(w).Flush()
	}
	s.log(map[string]any{"event": "begun", "host": host})
	select {
	case <-r.Context().Done():
		s.log(map[string]any{"event": "hung-up", "host": host})
	case <-time.After(s.wait):
	}
}

func (s *server) answer(host string) http.Handler {
	return http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		body, err := io.ReadAll(io.LimitReader(r.Body, limit))
		if err != nil {
			return
		}
		if s.wait > 0 && asksTheModel(host, r) {
			s.keepWaiting(w, r, host, body)
			if r.Context().Err() != nil {
				return
			}
		}
		asked := s.vendor.answer(w, host, r, body)
		s.log(map[string]any{"event": "request", "host": host, "method": r.Method, "path": r.URL.Path,
			"asked": asked, "canary": s.holdsCanary(r, body)})
	})
}

// oneConn is a listener that hands out a single connection, so http.Server can serve a tunnel.
type oneConn struct {
	conn net.Conn
	once sync.Once
	done chan struct{}
}

type closing struct {
	net.Conn
	once *sync.Once
	done chan struct{}
}

func (c closing) Close() error {
	c.once.Do(func() { close(c.done) })
	return c.Conn.Close()
}

func (l *oneConn) Accept() (net.Conn, error) {
	var conn net.Conn
	l.once.Do(func() { conn = l.conn })
	if conn != nil {
		return conn, nil
	}
	<-l.done
	return nil, net.ErrClosed
}
func (l *oneConn) Close() error   { return nil }
func (l *oneConn) Addr() net.Addr { return l.conn.LocalAddr() }

func (s *server) tunnel(raw net.Conn) {
	defer raw.Close()
	reader := bufio.NewReader(raw)
	request, err := http.ReadRequest(reader)
	if err != nil {
		return
	}
	host, port, err := net.SplitHostPort(request.Host)
	if request.Method != http.MethodConnect || err != nil || port != "443" || reader.Buffered() > 0 {
		fmt.Fprint(raw, "HTTP/1.1 403 Forbidden\r\nContent-Length: 0\r\n\r\n")
		s.log(map[string]any{"event": "refused", "host": request.Host, "method": request.Method})
		return
	}
	leaf, err := s.authority.leaf(host)
	if err != nil {
		return
	}
	fmt.Fprint(raw, "HTTP/1.1 200 Connection established\r\n\r\n")
	secure := tls.Server(raw, &tls.Config{Certificates: []tls.Certificate{*leaf}, NextProtos: []string{"http/1.1"}})
	if err := secure.Handshake(); err != nil {
		s.log(map[string]any{"event": "untrusted", "host": host})
		return
	}
	done := make(chan struct{})
	listener := &oneConn{conn: closing{secure, new(sync.Once), done}, done: done}
	_ = (&http.Server{Handler: s.answer(host)}).Serve(listener)
}

func (s *server) serve(listener net.Listener) error {
	s.log(map[string]any{"event": "start"})
	for {
		conn, err := listener.Accept()
		if err != nil {
			return err
		}
		go s.tunnel(conn)
	}
}

func seed(in io.Reader, folder string) error {
	var files map[string]string
	if err := json.NewDecoder(io.LimitReader(in, limit)).Decode(&files); err != nil {
		return err
	}
	for name, content := range files {
		if filepath.Base(name) != name {
			return fmt.Errorf("%s: a seeded file is directly in the profile", name)
		}
		if err := os.WriteFile(filepath.Join(folder, name), []byte(content), 0o600); err != nil {
			return err
		}
	}
	return nil
}

func run(args []string) error {
	if len(args) == 2 && args[0] == "ca" {
		return writeAuthority(args[1])
	}
	if len(args) == 1 && args[0] == "seed" {
		return seed(os.Stdin, profile)
	}
	if len(args) == 0 || args[0] != "serve" {
		return fmt.Errorf("usage: vendorstub ca FOLDER | seed | serve")
	}
	flags := flag.NewFlagSet("serve", flag.ContinueOnError)
	listen := flags.String("listen", ":3128", "the proxy's address")
	mode := flags.String("mode", "answer", "answer, tool to ask for a tool first, endless, or late")
	meaning := flags.String("meaning", "", "the explanation to give")
	evidence := flags.String("evidence", "", "the words to quote")
	folder := flags.String("ca", "/ca", "the folder with the throwaway authority")
	canaries := flags.String("canary", "", "values no request may hold, separated by commas")
	if err := flags.Parse(args[1:]); err != nil {
		return err
	}
	wait, known := map[string]time.Duration{"answer": 0, "tool": 0, "endless": 24 * time.Hour, "late": time.Minute}[*mode]
	if !known {
		return fmt.Errorf("unknown mode %s", *mode)
	}
	authority, err := readAuthority(*folder)
	if err != nil {
		return err
	}
	listener, err := net.Listen("tcp", *listen)
	if err != nil {
		return err
	}
	stub := &server{authority: authority, canaries: strings.Split(*canaries, ","), out: os.Stdout, wait: wait,
		vendor: vendor{tool: *mode == "tool", meaning: *meaning, evidence: *evidence}}
	return stub.serve(listener)
}

func main() {
	if err := run(os.Args[1:]); err != nil {
		fmt.Fprintln(os.Stderr, "vendorstub:", err)
		os.Exit(1)
	}
}
