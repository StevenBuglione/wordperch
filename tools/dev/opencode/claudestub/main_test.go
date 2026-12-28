package main

import (
	"bytes"
	"encoding/json"
	"os"
	"strings"
	"testing"
	"time"
)

func call(t *testing.T, stdin string, args ...string) (int, string, string) {
	var out, errs bytes.Buffer
	code := run(args, strings.NewReader(stdin), &out, &errs, func(time.Duration) {})
	return code, out.String(), errs.String()
}

func TestSignInStatusExplainAndSignOut(t *testing.T) {
	t.Setenv("CLAUDE_CONFIG_DIR", t.TempDir())
	t.Setenv("HTTPS_PROXY", "http://10.0.0.2:3128")
	status := func() bool {
		_, out, _ := call(t, "", "auth", "status", "--json")
		var reply map[string]any
		if err := json.Unmarshal([]byte(out), &reply); err != nil {
			t.Fatal(err)
		}
		return reply["loggedIn"] == true
	}
	if status() {
		t.Fatal("signed in before signing in")
	}
	if code, _, _ := call(t, "--print\n", "--print"); code == 0 {
		t.Fatal("explained while signed out")
	}
	if code, out, _ := call(t, "wrong-code\n", "auth", "login", "--claudeai"); code == 0 || !strings.Contains(out, "https://claude.ai/oauth/authorize?") || status() {
		t.Fatalf("a wrong code signed in: %d %q", code, out)
	}
	if code, _, _ := call(t, "good-code-123\n", "auth", "login", "--claudeai"); code != 0 || !status() {
		t.Fatal("the good code did not sign in")
	}
	code, out, _ := call(t, "Mara left the old iron key with Jory.", "--print", "--model", "haiku")
	lines := strings.Split(strings.TrimSpace(out), "\n")
	if code != 0 || len(lines) != 2 || !strings.Contains(lines[1], `"evidence":"left the old iron key with Jory"`) {
		t.Fatalf("explain: %d %q", code, out)
	}
	if code, _, _ := call(t, "", "auth", "logout"); code != 0 || status() {
		t.Fatal("still signed in after signing out")
	}
	if code, _, _ := call(t, "", "mcp", "add"); code == 0 {
		t.Fatal("ran an unsupported command")
	}
}

func TestExplainNeedsTheProxy(t *testing.T) {
	dir := t.TempDir()
	t.Setenv("CLAUDE_CONFIG_DIR", dir)
	os.Unsetenv("HTTPS_PROXY")
	if err := os.WriteFile(dir+"/signed-in", nil, 0o600); err != nil {
		t.Fatal(err)
	}
	if code, _, errs := call(t, "text", "--print"); code == 0 || !strings.Contains(errs, "no proxy") {
		t.Fatalf("explained without the proxy: %q", errs)
	}
}

func TestASignInCanBeRefreshedOnRequest(t *testing.T) {
	dir := t.TempDir()
	t.Setenv("CLAUDE_CONFIG_DIR", dir)
	t.Setenv("HTTPS_PROXY", "http://10.0.0.2:3128")
	if code, _, _ := call(t, "good-code-123\n", "auth", "login", "--claudeai"); code != 0 || current() != 1 {
		t.Fatal("signed in without a numbered sign-in")
	}
	if data, _ := os.ReadFile(dir + "/.claude.json"); string(data) != account(reader) {
		t.Fatalf("account %q", data)
	}
	if code, _, _ := call(t, "text [refresh]", "--print"); code != 0 || current() != 2 {
		t.Fatal("did not refresh")
	}
	if code, _, _ := call(t, "text [expect-refresh-2]", "--print"); code != 0 {
		t.Fatal("did not see its own refresh")
	}
	if code, _, errs := call(t, "text [expect-refresh-1]", "--print"); code == 0 || !strings.Contains(errs, "stale") {
		t.Fatal("accepted a stale sign-in")
	}
	if code, _, _ := call(t, "text [other-account]", "--print"); code != 0 || current() != 3 {
		t.Fatal("did not refresh for another account")
	}
	if data, _ := os.ReadFile(dir + "/.claude.json"); string(data) != account("someone-else") {
		t.Fatalf("account %q", data)
	}
	if code, _, _ := call(t, "text [malformed]", "--print"); code != 0 || current() != 0 {
		t.Fatal("did not write the malformed sign-in")
	}
	call(t, "", "auth", "logout")
	if _, err := os.Stat(dir + "/.credentials.json"); !os.IsNotExist(err) {
		t.Fatal("signing out kept the sign-in")
	}
}

func TestAToolServerNobodyAnswersForIsntConnected(t *testing.T) {
	dir := t.TempDir()
	t.Setenv("CLAUDE_CONFIG_DIR", dir)
	t.Setenv("HTTPS_PROXY", "http://10.0.0.2:3128")
	if err := os.WriteFile(dir+"/signed-in", nil, 0o600); err != nil {
		t.Fatal(err)
	}
	config := `{"mcpServers":{"wordperch":{"type":"http","url":"http://127.0.0.1:9/mcp","headers":{"Authorization":"Bearer wpt_x"}}}}`
	_, out, _ := call(t, "text", "--print", "--mcp-config", config)
	if !strings.Contains(out, `"mcp_servers":[{"name":"wordperch","status":"failed"}]`) {
		t.Fatalf("started with %q", out)
	}
}
