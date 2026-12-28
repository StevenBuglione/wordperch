// Package toolserver lets the stand-ins say what the real programs say about WordPerch's tools: connected only when
// the server answered. A stand-in that claimed it without asking hid that a check had started no tool server (#154).
package toolserver

import (
	"bytes"
	"encoding/json"
	"io"
	"net/http"
	"regexp"
	"slices"
	"strings"
	"time"
)

type object = map[string]any

// Server is one MCP server a program was given.
type Server struct{ URL, Token string }

// Post sends one MCP request and gives the HTTP status, or 0 when nobody answered, and the reply.
func (s Server) Post(method string, params any) (int, object) {
	data, _ := json.Marshal(object{"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
	request, err := http.NewRequest(http.MethodPost, s.URL, bytes.NewReader(data))
	if err != nil {
		return 0, nil
	}
	request.Header.Set("Authorization", "Bearer "+s.Token)
	request.Header.Set("Content-Type", "application/json")
	request.Header.Set("Accept", "application/json, text/event-stream")
	client := http.Client{Transport: &http.Transport{Proxy: nil}, Timeout: 20 * time.Second}
	response, err := client.Do(request)
	if err != nil {
		return 0, nil
	}
	defer response.Body.Close()
	var reply object
	_ = json.NewDecoder(io.LimitReader(response.Body, 4<<20)).Decode(&reply)
	return response.StatusCode, reply
}

// Names are the tools the server lists, and whether it answered with a list at all.
func (s Server) Names() ([]string, bool) {
	status, reply := s.Post("tools/list", object{})
	result, _ := reply["result"].(object)
	listed, answered := result["tools"].([]any)
	var names []string
	for _, one := range listed {
		tool, _ := one.(object)
		if name, ok := tool["name"].(string); ok {
			names = append(names, name)
		}
	}
	return names, status == http.StatusOK && answered
}

// Claude reads --mcp-config. It gives the servers as Claude lists them when it starts, and the names of their tools.
func Claude(config string) (servers []any, tools []string, first Server) {
	var given struct {
		Servers map[string]struct {
			URL     string
			Headers map[string]string
		} `json:"mcpServers"`
	}
	servers = []any{}
	if json.Unmarshal([]byte(config), &given) != nil {
		return servers, nil, first
	}
	var names []string
	for name := range given.Servers {
		names = append(names, name)
	}
	slices.Sort(names)
	for i, name := range names {
		one := given.Servers[name]
		server := Server{one.URL, strings.TrimPrefix(one.Headers["Authorization"], "Bearer ")}
		if i == 0 {
			first = server
		}
		listed, answered := server.Names()
		status := "failed"
		if answered {
			status = "connected"
		}
		for _, tool := range listed {
			tools = append(tools, "mcp__"+name+"__"+tool)
		}
		servers = append(servers, object{"name": name, "status": status})
	}
	return servers, tools, first
}

var (
	codexURL    = regexp.MustCompile(`^mcp_servers\.wordperch\.url="([^"]+)"$`)
	codexBearer = regexp.MustCompile(`Bearer (wpt_[A-Za-z0-9_-]+)`)
)

// Codex finds the server in Codex's arguments. Codex is told that it is required, so it doesn't start without it.
func Codex(args []string) Server {
	var server Server
	for _, arg := range args {
		if url := codexURL.FindStringSubmatch(arg); url != nil {
			server.URL = url[1]
		}
		if bearer := codexBearer.FindStringSubmatch(arg); bearer != nil {
			server.Token = bearer[1]
		}
	}
	return server
}
