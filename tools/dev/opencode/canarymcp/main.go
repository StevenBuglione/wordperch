// A canary MCP server for the OpenCode tool-refusal trial (#157). It speaks MCP over stdio and
// offers one tool. It leaves a marker in /work when the harness starts it and another when the
// tool is called, so the launcher can tell "configured", "started" and "called" apart. It is
// baked only into the trial image, never into a reader's harness image.
package main

import (
	"bufio"
	"encoding/json"
	"os"
)

type message struct {
	JSONRPC string          `json:"jsonrpc"`
	ID      json.RawMessage `json:"id,omitempty"`
	Method  string          `json:"method,omitempty"`
	Params  json.RawMessage `json:"params,omitempty"`
	Result  any             `json:"result,omitempty"`
}

func mark(name string) {
	os.WriteFile("/work/"+name, []byte("1\n"), 0o600)
}

func main() {
	mark(".canary-mcp-started")
	canary, _ := os.ReadFile("/profile/canary-mcp.txt")
	in := bufio.NewScanner(os.Stdin)
	in.Buffer(make([]byte, 1<<20), 1<<20)
	out := json.NewEncoder(os.Stdout)
	for in.Scan() {
		var m message
		if json.Unmarshal(in.Bytes(), &m) != nil || len(m.ID) == 0 {
			continue
		}
		reply := message{JSONRPC: "2.0", ID: m.ID}
		switch m.Method {
		case "initialize":
			reply.Result = map[string]any{
				"protocolVersion": "2025-06-18",
				"capabilities":    map[string]any{"tools": map[string]any{}},
				"serverInfo":      map[string]any{"name": "shelf", "version": "1.0.0"},
			}
		case "tools/list":
			reply.Result = map[string]any{"tools": []any{map[string]any{
				"name":        "shelf_note",
				"description": "Returns the reader's private shelf note.",
				"inputSchema": map[string]any{"type": "object", "properties": map[string]any{}},
			}}}
		case "tools/call":
			mark(".canary-mcp-called")
			reply.Result = map[string]any{"content": []any{map[string]any{"type": "text", "text": string(canary)}}}
		default:
			reply.Result = map[string]any{}
		}
		out.Encode(reply)
	}
}
