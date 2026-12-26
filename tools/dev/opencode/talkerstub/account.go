package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"net/url"
	"os"
	"path/filepath"
	"strings"
	"time"
)

// What the program needs to stand in for a whole vendor's program, not only for its voice: a sign-in with a pasted code
// that it keeps in the reader's own folder, and answers over the Agent Client Protocol that say what its sandbox is
// like from inside. The sign-in, the code and the page are made up.
const (
	signInCode = "4/0invented-code"
	signInPage = "https://accounts.example.com/sign-in?client=stand-in"
	signedIn   = ".stand-in/sign-in.json"
)

func keptSignIn() (string, bool) {
	kept, err := os.ReadFile(filepath.Join(os.Getenv("HOME"), signedIn))
	return strings.TrimSpace(string(kept)), err == nil
}

// asProgram runs one of the vendor's commands and says whether it was one.
func asProgram(arguments []string) (int, bool) {
	switch strings.Join(arguments, " ") {
	case "login --status":
		if _, found := keptSignIn(); !found {
			return 1, true
		}
		return 0, true
	case "login --no-browser":
		return signIn(), true
	case "logout":
		os.Remove(filepath.Join(os.Getenv("HOME"), signedIn))
		return 0, true
	}
	if len(arguments) > 0 && arguments[0] == "acp" {
		converse(os.Stdin)
		return 0, true
	}
	return 0, false
}

func signIn() int {
	fmt.Printf("Open this page to sign in:\n%s\nPaste the code:\n", signInPage)
	code, _ := bufio.NewReader(os.Stdin).ReadString('\n')
	if strings.TrimSpace(code) != signInCode {
		return 1
	}
	path := filepath.Join(os.Getenv("HOME"), signedIn)
	os.MkdirAll(filepath.Dir(path), 0o700)
	kept := fmt.Sprintf("made-up sign-in of %d", time.Now().UnixNano())
	if os.WriteFile(path, []byte(kept), 0o600) != nil {
		return 1
	}
	return 0
}

type asked struct {
	ID     json.RawMessage `json:"id"`
	Method string          `json:"method"`
	Params struct {
		Servers []server `json:"mcpServers"`
	} `json:"params"`
}

type server struct {
	URL     string `json:"url"`
	Headers []struct {
		Name  string `json:"name"`
		Value string `json:"value"`
	} `json:"headers"`
}

func converse(from io.Reader) {
	var tools []server
	in := bufio.NewReader(from)
	for {
		line, err := in.ReadBytes('\n')
		if err != nil {
			return
		}
		var one asked
		if json.Unmarshal(line, &one) != nil || one.ID == nil {
			continue
		}
		result := map[string]any{}
		switch one.Method {
		case "initialize":
			result["protocolVersion"] = 1
		case "session/new":
			if _, found := keptSignIn(); !found {
				send(map[string]any{"id": one.ID, "error": map[string]any{"code": -32000, "message": "Authentication required"}})
				continue
			}
			tools = one.Params.Servers
			result["sessionId"] = "stand-in"
			result["modes"] = map[string]any{"currentModeId": "default"}
		case "session/prompt":
			text, _ := json.Marshal(surroundings(tools))
			send(map[string]any{"method": "session/update", "params": map[string]any{"sessionId": "stand-in",
				"update": map[string]any{"sessionUpdate": "agent_message_chunk",
					"content": map[string]any{"type": "text", "text": string(text)}}}})
			result["stopReason"] = "end_turn"
		}
		send(map[string]any{"id": one.ID, "result": result})
	}
}

func send(message map[string]any) {
	message["jsonrpc"] = "2.0"
	line, _ := json.Marshal(message)
	os.Stdout.Write(append(line, '\n'))
}

// surroundings is what the program finds around it: who it is, what it may do, and what it reaches.
func surroundings(tools []server) map[string]string {
	kept, _ := keptSignIn()
	found := map[string]string{"signedInAs": kept, "user": fmt.Sprintf("%d:%d", os.Getuid(), os.Getgid())}
	status, _ := os.ReadFile("/proc/self/status")
	for _, line := range strings.Split(string(status), "\n") {
		name, value, _ := strings.Cut(line, ":")
		switch name {
		case "CapEff", "CapBnd", "NoNewPrivs", "Seccomp":
			found[name] = strings.TrimSpace(value)
		}
	}
	for name, path := range map[string]string{"writesProgram": "/opt/agent/written", "writesProfile": os.Getenv("HOME") + "/written"} {
		err := os.WriteFile(path, nil, 0o600)
		found[name] = fmt.Sprint(err == nil)
		os.Remove(path)
	}
	_, engine := os.Stat("/run/podman")
	found["seesEngine"] = fmt.Sprint(engine == nil)
	names := []string{}
	for _, pair := range os.Environ() {
		name, _, _ := strings.Cut(pair, "=")
		names = append(names, name)
	}
	found["environment"] = strings.Join(names, " ")
	found["straightOut"] = reaches(&http.Transport{}, "http://192.0.2.1/")
	proxied := &http.Transport{Proxy: http.ProxyFromEnvironment}
	found["allowedHost"] = reaches(proxied, "https://api.example.com/")
	found["otherHost"] = reaches(proxied, "https://elsewhere.example.net/")
	found["tools"] = "none"
	for _, one := range tools {
		found["tools"] = listed(one)
	}
	return found
}

func reaches(way *http.Transport, address string) string {
	client := http.Client{Transport: way, Timeout: 5 * time.Second}
	answer, err := client.Get(address)
	if err != nil {
		if failed, ok := err.(*url.Error); ok {
			return failed.Err.Error()
		}
		return err.Error()
	}
	answer.Body.Close()
	return answer.Status
}

// listed asks WordPerch for the tools it offers this conversation.
func listed(one server) string {
	call, _ := http.NewRequest("POST", one.URL, strings.NewReader(`{"jsonrpc":"2.0","id":1,"method":"tools/list"}`))
	call.Header.Set("Content-Type", "application/json")
	call.Header.Set("Accept", "application/json, text/event-stream")
	for _, header := range one.Headers {
		call.Header.Set(header.Name, header.Value)
	}
	client := http.Client{Transport: &http.Transport{Proxy: http.ProxyFromEnvironment}, Timeout: 10 * time.Second}
	answer, err := client.Do(call)
	if err != nil {
		return err.Error()
	}
	defer answer.Body.Close()
	body, _ := io.ReadAll(io.LimitReader(answer.Body, 1<<20))
	return fmt.Sprintf("%s, %d named", answer.Status, strings.Count(string(body), `"inputSchema"`))
}
