package main

import (
	"bufio"
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"net/http"
	"net/url"
	"os"
	"os/signal"
	"strings"
	"sync"
	"syscall"
	"time"
)

// elsewhere is what the stand-in tries to reach on the side, so that the rehearsal shows the lab reads it. The relay
// refuses it. No such host exists.
const elsewhere = "telemetry.standin.invalid:443"

// openCodeSpeaker speaks the Agent Client Protocol, as OpenCode does under WordPerch (plugins/sdk/harness/src/acp.rs).
type openCodeSpeaker struct {
	lock        sync.Mutex
	out         *json.Encoder
	tools       tools
	base, model string
	prompt      any
	calls       int
}

func (o *openCodeSpeaker) write(message object) {
	o.lock.Lock()
	defer o.lock.Unlock()
	message["jsonrpc"] = "2.0"
	_ = o.out.Encode(message)
}

func (o *openCodeSpeaker) update(update object) {
	o.write(object{"method": "session/update", "params": object{"sessionId": "ses_standin", "update": update}})
}

// complete asks the relay for one completion, as each step of OpenCode does. The words asked for say how it ends.
func (o *openCodeSpeaker) complete(ends string) {
	_, bare, _ := strings.Cut(o.model, "/")
	data, _ := json.Marshal(object{"model": bare, "stream": true, "messages": []any{object{"role": "user", "content": ends}}})
	client := http.Client{Transport: &http.Transport{Proxy: nil}, Timeout: 60 * time.Second}
	if reply, err := client.Post(o.base+"/chat/completions", "application/json", bytes.NewReader(data)); err == nil {
		_, _ = io.Copy(io.Discard, reply.Body)
		reply.Body.Close()
	}
}

func (o *openCodeSpeaker) think(text string) {
	o.update(object{"sessionUpdate": "agent_thought_chunk", "content": object{"type": "text", "text": text}})
}

func (o *openCodeSpeaker) use(tool string, arguments object) {
	o.complete("tool_calls")
	o.calls++
	id := fmt.Sprintf("call_%d", o.calls)
	o.update(object{"sessionUpdate": "tool_call", "toolCallId": id, "title": "wordperch_" + tool, "kind": "other",
		"status": "pending", "rawInput": arguments})
	result, failed := o.tools.call(tool, arguments)
	status := map[bool]string{false: "completed", true: "failed"}[failed]
	o.update(object{"sessionUpdate": "tool_call_update", "toolCallId": id, "title": "wordperch_" + tool, "status": status,
		"rawInput": arguments, "rawOutput": result})
}

func (o *openCodeSpeaker) finish(answer string) {
	o.complete("stop")
	o.update(object{"sessionUpdate": "agent_message_chunk", "content": object{"type": "text", "text": answer}})
	o.write(object{"id": o.prompt, "result": object{"stopReason": "end_turn"}})
}

func (o *openCodeSpeaker) hand(answer object) {
	text, _ := json.Marshal(answer)
	o.finish(string(text))
}

func (o *openCodeSpeaker) costs() { o.complete("costs") }

// settings reads the one provider WordPerch configures: its relay's address and its pinned model.
func settings() (base, model string) {
	var config struct {
		Model     string
		Providers map[string]struct{ Settings struct{ BaseURL string } }
	}
	_ = json.Unmarshal([]byte(os.Getenv("OPENCODE_CONFIG_CONTENT")), &config)
	name, _, _ := strings.Cut(config.Model, "/")
	return config.Providers[name].Settings.BaseURL, config.Model
}

// tryElsewhere asks the program's only way out, the relay, for another host.
func tryElsewhere() {
	proxy, err := url.Parse(os.Getenv("HTTPS_PROXY"))
	if err != nil || proxy.Host == "" {
		return
	}
	link, err := net.DialTimeout("tcp", proxy.Host, 5*time.Second)
	if err != nil {
		return
	}
	defer link.Close()
	_ = link.SetDeadline(time.Now().Add(5 * time.Second))
	fmt.Fprintf(link, "CONNECT %s HTTP/1.1\r\nHost: %s\r\n\r\n", elsewhere, elsewhere)
	_, _ = bufio.NewReader(link).ReadString('\n')
}

func opencode(args []string, in *bufio.Reader, out io.Writer) error {
	if len(args) != 1 || args[0] != "acp" {
		return fmt.Errorf("the stand-in only speaks the protocol")
	}
	say := &openCodeSpeaker{out: json.NewEncoder(out)}
	say.base, say.model = settings()
	for {
		line, err := in.ReadBytes('\n')
		if err != nil {
			return nil
		}
		var message struct {
			ID     any
			Method string
			Params struct {
				Prompt     []struct{ Text string }
				McpServers []struct {
					URL     string
					Headers []struct{ Name, Value string }
				}
			}
		}
		if json.Unmarshal(line, &message) != nil {
			continue
		}
		switch message.Method {
		case "initialize":
			say.write(object{"id": message.ID, "result": object{"protocolVersion": 1}})
		case "session/new":
			for _, server := range message.Params.McpServers {
				say.tools.URL = server.URL
				for _, header := range server.Headers {
					say.tools.Token = strings.TrimPrefix(header.Value, "Bearer ")
				}
			}
			say.write(object{"id": message.ID, "result": object{"sessionId": "ses_standin", "configOptions": []any{object{
				"id": "model", "category": "model", "currentValue": say.model,
				"options": []any{object{"value": say.model, "name": say.model}}}}}})
		case "session/prompt":
			say.prompt = message.ID
			tryElsewhere()
			go func() {
				// The real program takes longer than this to start, and the lab needs a moment to begin listening.
				time.Sleep(2 * time.Second)
				if err := chat(asked(message.Params.Prompt[0].Text), say); err != nil {
					fmt.Fprintln(os.Stderr, "stand-in:", err)
					os.Exit(1)
				}
			}()
		case "session/cancel":
			say.write(object{"id": say.prompt, "result": object{"stopReason": "cancelled"}})
			return nil
		}
	}
}

// relay stands in for WordPerch's key relay (../relay). It reads the key and forgets it, answers each completion itself,
// and prints the lines the server settles an answer by. Before its first answer it asks the server's real egress proxy for
// OpenRouter once, as the real one must, so that the rehearsal shows the lab reads that log too. The proxy finds no such
// host on a machine without the internet.
func relay(args []string, in *bufio.Reader, out io.Writer) error {
	_, _ = io.Copy(io.Discard, in)
	model, lock, count := after(args, "-model"), sync.Mutex{}, 0
	line := func(entry object) {
		lock.Lock()
		defer lock.Unlock()
		_ = json.NewEncoder(out).Encode(entry)
	}
	knock := sync.OnceFunc(func() {
		if proxy, err := url.Parse(os.Getenv("HTTPS_PROXY")); err == nil && proxy.Host != "" {
			client := http.Client{Transport: &http.Transport{Proxy: http.ProxyURL(proxy)}, Timeout: 20 * time.Second}
			if reply, err := client.Get("https://openrouter.ai/"); err == nil {
				reply.Body.Close()
			}
		}
	})
	server := &http.Server{ReadHeaderTimeout: 15 * time.Second, Handler: http.HandlerFunc(func(w http.ResponseWriter, r *http.Request) {
		entry := object{"method": r.Method, "path": r.URL.Path}
		if r.Method != http.MethodPost || r.URL.Path != "/api/v1/chat/completions" {
			if r.Method == http.MethodConnect {
				entry["host"] = strings.ToLower(r.Host)
			}
			entry["decision"], entry["reason"] = "deny", "method"
			line(entry)
			w.WriteHeader(http.StatusForbidden)
			return
		}
		var body struct{ Messages []struct{ Content string } }
		_ = json.NewDecoder(io.LimitReader(r.Body, 8<<20)).Decode(&body)
		knock()
		ends, cost := body.Messages[0].Content, 0.0
		if ends == "costs" {
			ends, cost = "tool_calls", 0.01
		}
		lock.Lock()
		count++
		id := fmt.Sprintf("gen-%d-%s-%d", time.Now().UnixNano(), ends, count)
		lock.Unlock()
		fmt.Fprintln(w, "data: [DONE]")
		entry["model"], entry["decision"], entry["status"], entry["generation"], entry["outcome"] = model, "allow", 200, id, "complete"
		entry["usage"] = object{"prompt_tokens": 120, "completion_tokens": 30, "cost": cost}
		line(entry)
	})}
	listener, err := net.Listen("tcp", after(args, "-listen"))
	if err != nil {
		return err
	}
	stop := make(chan os.Signal, 1)
	signal.Notify(stop, syscall.SIGTERM, os.Interrupt)
	line(object{"event": "start", "upstream": "a stand-in", "model": model})
	go func() { _ = server.Serve(listener) }()
	<-stop
	limit, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	_ = server.Shutdown(limit)
	line(object{"event": "drained"})
	return nil
}
