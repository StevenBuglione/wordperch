// Command claudestub stands in for Anthropic's Claude program in WordPerch's live checks (#175). It answers the
// commands WordPerch runs (auth status, auth login, auth logout, --version and one Explain in --print mode) the way
// the server's tests' fake does, keeping its sign-in as a file in CLAUDE_CONFIG_DIR. It talks to no one and holds
// no account. It is static, so its image is built FROM scratch and nothing is downloaded.
package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	"wordperch.dev/opencodelab/toolserver"
)

const (
	version = "9.9.9"
	// The only code the stand-in accepts. Any other is refused, as Claude refuses a wrong code.
	goodCode = "good-code-123"
	// A passage holding this word keeps the stand-in busy until it is stopped, for cancellation checks.
	slow = "[slow]"
	// The account the stand-in signs in to, as Claude records it in .claude.json.
	reader = "standin-reader"
)

func marker() string { return filepath.Join(os.Getenv("CLAUDE_CONFIG_DIR"), "signed-in") }

func profileFile(name string) string { return filepath.Join(os.Getenv("CLAUDE_CONFIG_DIR"), name) }

// A synthetic sign-in in the shape Claude keeps, numbered so a check can tell which one a run saw.
func credentials(n int) string {
	return fmt.Sprintf(`{"claudeAiOauth":{"accessToken":"standin-access-%d","refreshToken":"standin-refresh-%d","expiresAt":4102444800000,"scopes":["user:inference"],"subscriptionType":null}}`, n, n)
}

func account(id string) string { return fmt.Sprintf(`{"oauthAccount":{"accountUuid":"%s"}}`, id) }

var generation = regexp.MustCompile(`"refreshToken":"standin-refresh-(\d+)"`)

// The number of the sign-in this run sees, or 0 without one.
func current() int {
	data, err := os.ReadFile(profileFile(".credentials.json"))
	if err != nil {
		return 0
	}
	found := generation.FindSubmatch(data)
	if found == nil {
		return 0
	}
	n, _ := strconv.Atoi(string(found[1]))
	return n
}

var expectation = regexp.MustCompile(`\[expect-refresh-(\d+)\]`)

// What a passage asks the stand-in to do with its sign-in, for the read-only volume checks. Nothing else reads them.
func refresh(passage string, errs io.Writer, wait func(time.Duration)) int {
	if found := expectation.FindStringSubmatch(passage); found != nil {
		if want, _ := strconv.Atoi(found[1]); current() != want {
			fmt.Fprintln(errs, "stale sign-in")
			return 1
		}
	}
	if strings.Contains(passage, "[pause]") {
		wait(3 * time.Second)
	}
	// Claude writes only in its own profile folder; the reader's volume must refuse this.
	if strings.Contains(passage, "[write-profile]") {
		if os.WriteFile("/profile/intruder", []byte("x"), 0o600) == nil {
			fmt.Fprintln(errs, "wrote the volume")
			return 1
		}
	}
	switch {
	case strings.Contains(passage, "[refresh]"):
		return save(credentials(current()+1), "", errs)
	case strings.Contains(passage, "[malformed]"):
		return save(`{"unexpected":true}`, "", errs)
	case strings.Contains(passage, "[other-account]"):
		return save(credentials(current()+1), "someone-else", errs)
	}
	return 0
}

func save(text, owner string, errs io.Writer) int {
	if owner != "" && os.WriteFile(profileFile(".claude.json"), []byte(account(owner)), 0o600) != nil {
		fmt.Fprintln(errs, "could not save the account")
		return 1
	}
	if os.WriteFile(profileFile(".credentials.json"), []byte(text), 0o600) != nil {
		fmt.Fprintln(errs, "could not save the sign-in")
		return 1
	}
	return 0
}

func signedIn() bool {
	_, err := os.Stat(marker())
	return err == nil
}

func run(args []string, in io.Reader, out, errs io.Writer, wait func(time.Duration)) int {
	switch {
	case len(args) == 1 && args[0] == "--version":
		fmt.Fprintf(out, "%s (stand-in)\n", version)
	case len(args) == 3 && args[0] == "auth" && args[1] == "status" && args[2] == "--json":
		status, _ := json.Marshal(map[string]any{"loggedIn": signedIn(), "authMethod": "claude.ai", "apiProvider": "firstParty"})
		fmt.Fprintln(out, string(status))
	case len(args) == 3 && args[0] == "auth" && args[1] == "login" && args[2] == "--claudeai":
		fmt.Fprintln(out, "Opening https://claude.ai/oauth/authorize?state=standin")
		code, _ := bufio.NewReader(in).ReadString('\n')
		if strings.TrimSpace(code) != goodCode {
			fmt.Fprintln(errs, "Invalid code")
			return 1
		}
		if err := os.WriteFile(marker(), []byte("signed in\n"), 0o600); err != nil {
			fmt.Fprintln(errs, "could not save the sign-in")
			return 1
		}
		if code := save(credentials(1), reader, errs); code != 0 {
			return code
		}
	case len(args) == 2 && args[0] == "auth" && args[1] == "logout":
		for _, name := range []string{marker(), profileFile(".credentials.json"), profileFile(".claude.json")} {
			if err := os.Remove(name); err != nil && !os.IsNotExist(err) {
				return 1
			}
		}
	case len(args) > 0 && args[0] == "--print":
		return explain(args, in, out, errs, wait)
	default:
		fmt.Fprintln(errs, "unsupported")
		return 2
	}
	return 0
}

func explain(args []string, in io.Reader, out, errs io.Writer, wait func(time.Duration)) int {
	passage, _ := io.ReadAll(io.LimitReader(in, 1<<20))
	if !signedIn() {
		fmt.Fprintln(errs, "Not logged in")
		return 1
	}
	// Real Claude reaches Anthropic only through the egress proxy, so the stand-in refuses without one.
	if !strings.HasPrefix(os.Getenv("HTTPS_PROXY"), "http://") {
		fmt.Fprintln(errs, "no proxy")
		return 1
	}
	if strings.Contains(string(passage), slow) {
		wait(10 * time.Minute)
	}
	if code := refresh(string(passage), errs, wait); code != 0 {
		return code
	}
	cwd, _ := os.Getwd()
	write := func(event map[string]any) {
		line, _ := json.Marshal(event)
		fmt.Fprintln(out, string(line))
	}
	config := ""
	if at := slices.Index(args, "--mcp-config"); at >= 0 && at+1 < len(args) {
		config = args[at+1]
	}
	servers, tools, _ := toolserver.Claude(config)
	write(map[string]any{"type": "system", "subtype": "init", "cwd": cwd, "session_id": "s", "tools": append([]string{"StructuredOutput"}, tools...),
		"mcp_servers": servers, "model": "claude-haiku-5-5", "permissionMode": "dontAsk", "slash_commands": []any{}, "skills": []any{},
		"apiKeySource": "none", "claude_code_version": version, "plugins": []any{}, "additional_directories": []any{}})
	write(map[string]any{"type": "result", "subtype": "success", "is_error": false, "session_id": "s", "permission_denials": []any{},
		"structured_output": map[string]string{"meaning": "Mara left the iron key with Jory beside the river.", "evidence": "left the old iron key with Jory"}})
	return 0
}

func main() {
	os.Exit(run(os.Args[1:], os.Stdin, os.Stdout, os.Stderr, time.Sleep))
}
