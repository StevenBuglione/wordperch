package main

import (
	"bufio"
	"bytes"
	"strings"
	"testing"
)

func TestAToolServerNobodyAnswersForIsntConnected(t *testing.T) {
	t.Setenv("CLAUDE_CONFIG_DIR", t.TempDir())
	t.Setenv("HTTPS_PROXY", "http://127.0.0.1:9")
	config := `{"mcpServers":{"wordperch":{"type":"http","url":"http://127.0.0.1:9/mcp","headers":{"Authorization":"Bearer wpt_x"}}}}`
	var out bytes.Buffer
	_ = claude([]string{"--print", "--input-format", "text", "--model", "haiku", "--mcp-config", config}, bufio.NewReader(strings.NewReader("text")), &out)
	if !strings.Contains(out.String(), `"mcp_servers":[{"name":"wordperch","status":"failed"}]`) {
		t.Fatalf("started with %q", out.String())
	}
}

func TestCodexDoesntStartWithoutItsToolServer(t *testing.T) {
	args := []string{"exec", "--config", `mcp_servers.wordperch.url="http://127.0.0.1:9/mcp"`}
	var out bytes.Buffer
	if err := codex(args, bufio.NewReader(strings.NewReader("text")), &out); err == nil || out.Len() > 0 {
		t.Fatalf("started: %v %q", err, out.String())
	}
}
