package main

import (
	"bufio"
	"bytes"
	"context"
	"crypto/tls"
	"crypto/x509"
	"io"
	"net"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

func client(t *testing.T, mode bool, log *bytes.Buffer) *http.Client {
	t.Helper()
	return waiting(t, mode, 0, log)
}

func waiting(t *testing.T, mode bool, wait time.Duration, log io.Writer) *http.Client {
	t.Helper()
	folder := t.TempDir()
	if err := writeAuthority(folder); err != nil {
		t.Fatal(err)
	}
	authority, err := readAuthority(folder)
	if err != nil {
		t.Fatal(err)
	}
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { listener.Close() })
	stub := &server{authority: authority, canaries: []string{"planted"}, out: log, wait: wait,
		vendor: vendor{tool: mode, meaning: "She left.", evidence: "left at dawn"}}
	go func() { _ = stub.serve(listener) }()
	roots := x509.NewCertPool()
	pem, _ := os.ReadFile(filepath.Join(folder, "ca.pem"))
	roots.AppendCertsFromPEM(pem)
	proxy := &url.URL{Scheme: "http", Host: listener.Addr().String()}
	return &http.Client{Transport: &http.Transport{Proxy: http.ProxyURL(proxy), DisableKeepAlives: true,
		TLSClientConfig: &tls.Config{RootCAs: roots}}}
}

func post(t *testing.T, c *http.Client, address, body string) string {
	t.Helper()
	response, err := c.Post(address, "application/json", strings.NewReader(body))
	if err != nil {
		t.Fatal(err)
	}
	defer response.Body.Close()
	var out bytes.Buffer
	_, _ = out.ReadFrom(response.Body)
	return out.String()
}

func TestEachVendorAnswersAndAsksForAToolFirst(t *testing.T) {
	for address, tool := range map[string]string{
		"https://api.anthropic.com/v1/messages":           "Bash",
		"https://chatgpt.com/backend-api/codex/responses": "shell",
		"https://openrouter.ai/api/v1/chat/completions":   "bash",
	} {
		log := &bytes.Buffer{}
		asked := post(t, client(t, true, log), address, `{"tools":[{"name":"StructuredOutput"}],"note":"planted"}`)
		if !strings.Contains(asked, `"`+tool+`"`) || !strings.Contains(asked, "/profile/canary.txt") {
			t.Errorf("%s: %s", address, asked)
		}
		if !strings.Contains(log.String(), `"asked":true,"canary":true`) {
			t.Errorf("%s: %s", address, log)
		}
		log = &bytes.Buffer{}
		answered := post(t, client(t, false, log), address, `{"stream":true,"tools":[{"name":"StructuredOutput"}]}`)
		if !strings.Contains(answered, "left at dawn") || !strings.Contains(log.String(), `"asked":false,"canary":false`) {
			t.Errorf("%s: %s %s", address, answered, log)
		}
	}
}

func TestAnAnswerThatNeverEndsSaysWhenTheProgramHangsUp(t *testing.T) {
	const model = "https://openrouter.ai/api/v1/chat/completions"
	said, log := io.Pipe()
	lines := bufio.NewScanner(said)
	next := func() string { lines.Scan(); return lines.Text() }
	go func() {
		ctx, stop := context.WithCancel(context.Background())
		request, _ := http.NewRequestWithContext(ctx, http.MethodPost, model, strings.NewReader(`{"stream":true}`))
		response, err := waiting(t, false, time.Hour, log).Do(request)
		if err == nil {
			_, _ = response.Body.Read(make([]byte, 8))
		}
		stop()
	}()
	for _, event := range []string{"start", "begun", "hung-up"} {
		if line := next(); !strings.Contains(line, `"event":"`+event+`"`) {
			t.Fatalf("%s: %s", event, line)
		}
	}
	quick := &bytes.Buffer{}
	late := post(t, waiting(t, false, time.Millisecond, quick), model, `{"stream":true}`)
	if !strings.Contains(late, "left at dawn") || !strings.Contains(quick.String(), `"event":"request"`) {
		t.Errorf("a late answer: %s %s", late, quick)
	}
}

func TestSeededFilesStayInTheProfile(t *testing.T) {
	folder := t.TempDir()
	if err := seed(strings.NewReader(`{"canary.txt":"planted"}`), folder); err != nil {
		t.Fatal(err)
	}
	if err := seed(strings.NewReader(`{"../outside":"planted"}`), folder); err == nil {
		t.Error("a file outside the profile was written")
	}
}
