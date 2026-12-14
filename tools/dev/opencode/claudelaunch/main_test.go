package main

import (
	"bytes"
	"encoding/base64"
	"encoding/json"
	"io"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

const nonce = "0123456789abcdef0123456789abcdef"

// Runs the launcher with a stand-in Claude script, returning what it wrote to standard error and its exit code.
func launch(t *testing.T, script string) (string, int) {
	t.Helper()
	dir := t.TempDir()
	claude = filepath.Join(dir, "claude")
	if err := os.WriteFile(claude, []byte("#!/bin/sh\n"+script), 0o755); err != nil {
		t.Fatal(err)
	}
	t.Setenv("TMPDIR", filepath.Join(dir, "tmp"))
	t.Setenv(nonceName, nonce)
	read, write, _ := os.Pipe()
	saved := os.Stderr
	os.Stderr = write
	code := run(nil)
	os.Stderr = saved
	write.Close()
	out, _ := io.ReadAll(read)
	return string(out), code
}

func signedIn(t *testing.T) {
	profile = t.TempDir()
	os.WriteFile(filepath.Join(profile, credentials), []byte(`{"claudeAiOauth":{"refreshToken":"one"}}`), 0o600)
	os.WriteFile(filepath.Join(profile, account), []byte(`{"oauthAccount":{"accountUuid":"reader"}}`), 0o600)
}

func frame(t *testing.T, stderr string) *result {
	for _, line := range strings.Split(stderr, "\n") {
		if strings.HasPrefix(line, "wordperch-result ") {
			parts := strings.Split(line, " ")
			if parts[1] != nonce {
				t.Fatal("wrong nonce")
			}
			data, _ := base64.StdEncoding.DecodeString(parts[2])
			var r result
			json.Unmarshal(data, &r)
			return &r
		}
	}
	return nil
}

func TestARefreshIsReportedOnceClaudeEnds(t *testing.T) {
	signedIn(t)
	stderr, code := launch(t, `[ -z "$WORDPERCH_RESULT_NONCE" ] || exit 9
printf '{"claudeAiOauth":{"refreshToken":"two"}}' > "$CLAUDE_CONFIG_DIR/.credentials.json"
echo said >&2`)
	if code != 0 || !strings.Contains(stderr, "said") {
		t.Fatalf("%d %q", code, stderr)
	}
	r := frame(t, stderr)
	if r == nil || r.Credentials != `{"claudeAiOauth":{"refreshToken":"two"}}` || r.Account != "reader" || r.CopyAccount != "reader" || len(r.From) != 64 {
		t.Fatalf("%+v", r)
	}
	// The volume itself is untouched: only the copy changed.
	data, _ := os.ReadFile(filepath.Join(profile, credentials))
	if !bytes.Contains(data, []byte(`"one"`)) {
		t.Fatal("the profile changed")
	}
}

func TestNothingIsReportedWithoutAChangeOrASignIn(t *testing.T) {
	signedIn(t)
	if stderr, _ := launch(t, "exit 4"); frame(t, stderr) != nil {
		t.Fatal("reported an unchanged sign-in")
	}
	profile = t.TempDir()
	if stderr, _ := launch(t, `echo '{}' > "$CLAUDE_CONFIG_DIR/.credentials.json"`); frame(t, stderr) != nil {
		t.Fatal("reported a sign-in made from nothing")
	}
}

func TestStoreReplacesOnlyTheFileTheRunStartedFrom(t *testing.T) {
	signedIn(t)
	from, _ := digest(filepath.Join(profile, credentials))
	write := func(expected, text string) int {
		read, w, _ := os.Pipe()
		w.WriteString(text)
		w.Close()
		saved := os.Stdin
		os.Stdin = read
		defer func() { os.Stdin = saved }()
		return store(expected)
	}
	if code := write(from, `{"claudeAiOauth":{"refreshToken":"two"}}`); code != 0 {
		t.Fatal(code)
	}
	// A second run that started from the same file loses, and changes nothing.
	if code := write(from, `{"claudeAiOauth":{"refreshToken":"three"}}`); code != conflict {
		t.Fatal(code)
	}
	data, _ := os.ReadFile(filepath.Join(profile, credentials))
	info, _ := os.Stat(filepath.Join(profile, credentials))
	if string(data) != `{"claudeAiOauth":{"refreshToken":"two"}}` || info.Mode().Perm() != 0o600 {
		t.Fatalf("%q %v", data, info.Mode())
	}
}
