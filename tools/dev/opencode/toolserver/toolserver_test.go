package toolserver

import (
	"fmt"
	"net/http"
	"net/http/httptest"
	"reflect"
	"testing"
)

const token = "wpt_standin"

func tools(t *testing.T) string {
	server := httptest.NewServer(http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		if r.Header.Get("Authorization") != "Bearer "+token {
			w.WriteHeader(http.StatusUnauthorized)
			return
		}
		fmt.Fprint(w, `{"jsonrpc":"2.0","id":1,"result":{"tools":[{"name":"search_book"}]}}`)
	}))
	t.Cleanup(server.Close)
	return server.URL
}

func closed(t *testing.T) string {
	server := httptest.NewServer(http.NotFoundHandler())
	server.Close()
	return server.URL
}

func silent(t *testing.T) string {
	server := httptest.NewServer(http.HandlerFunc(func(http.ResponseWriter, *http.Request) {}))
	t.Cleanup(server.Close)
	return server.URL
}

func TestAServerIsConnectedOnlyWhenItAnswers(t *testing.T) {
	config := `{"mcpServers":{"wordperch":{"type":"http","url":"%s","headers":{"Authorization":"Bearer %s"}}}}`
	for name, one := range map[string]struct {
		url, token, status string
		tools              []string
	}{
		"it answers":           {tools(t), token, "connected", []string{"mcp__wordperch__search_book"}},
		"nobody is there":      {closed(t), token, "failed", nil},
		"it refuses the token": {tools(t), "wpt_other", "failed", nil},
		"it lists nothing":     {silent(t), token, "failed", nil},
	} {
		servers, listed, _ := Claude(fmt.Sprintf(config, one.url, one.token))
		if want := []any{object{"name": "wordperch", "status": one.status}}; !reflect.DeepEqual(servers, want) || !reflect.DeepEqual(listed, one.tools) {
			t.Errorf("%s: %v %v", name, servers, listed)
		}
	}
}

func TestNoServerIsNamedWhenNoneWasGiven(t *testing.T) {
	for _, config := range []string{"", "{}", `{"mcpServers":{}}`} {
		if servers, listed, _ := Claude(config); len(servers) != 0 || len(listed) != 0 {
			t.Errorf("%q: %v %v", config, servers, listed)
		}
	}
}

func TestCodexsServerIsFoundInItsArguments(t *testing.T) {
	args := []string{"exec", "--config", `mcp_servers.wordperch.url="` + tools(t) + `"`, "--config", `mcp_servers.wordperch.http_headers={Authorization="Bearer ` + token + `"}`}
	if names, answered := Codex(args).Names(); !answered || !reflect.DeepEqual(names, []string{"search_book"}) {
		t.Errorf("%v %v", names, answered)
	}
	if _, answered := Codex([]string{"exec"}).Names(); answered {
		t.Error("connected without a server")
	}
}
