// Command chatstub stands in for Claude Code and Codex while the live-chat lab is rehearsed (#227). It takes the
// commands WordPerch gives them, by the name it was started under, prints the frames they print, and really calls
// WordPerch's own tools over the bridge. It holds no account and never opens a connection to a vendor.
//
// The round (tools/dev/round_lab.py) also starts it as `opencode`, which speaks the Agent Client Protocol and asks its
// relay for every completion, and as `relay`, which stands in for WordPerch's own key relay: it answers completions
// itself and prints the same lines. See opencode.go.
//
// Each of the lab's questions gets its own behaviour: one that thinks and looks things up, one that asks for a chapter
// past the reader's place and lets the name from it slip into its thinking, one that keeps going until it is stopped,
// one that reads an earlier chat, and the app's own "Catch me up", which is answered in its form.
//
// Started as `probe`, it is the lab's own check that a token still opens the tools: it reads the token from standard
// input, asks for the list of tools and prints the HTTP status. The live run uses that part too.
package main

import (
	"bufio"
	"bytes"
	"encoding/base64"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"
)

var version = "9.9.9"

// The words that tell the lab's questions apart, as in tools/dev/chat_lab_story.py.
const (
	lookUp  = "brass compass"
	unread  = "open chapter 5"
	endless = "retell chapters 1 to 3"
	earlier = "earlier chat about this book"
	why     = "Explain this in plain words."
	ties    = "to whom? Show me"
	joined  = "connected to? Show me"
	last    = "What was the last chapter about?"
	quiz    = "Quiz me on chapter 3"
	summary = "Summarise the story so far"
	outside = "/etc/passwd"
	costly  = "say that this costs extra"
	catchUp = "You help one reader back into a book"
	secret  = "Ottoline Vane"
)

type object = map[string]any

type tools struct{ url, token string }

func (t tools) post(method string, params object) (int, object) {
	data, _ := json.Marshal(object{"jsonrpc": "2.0", "id": 1, "method": method, "params": params})
	request, err := http.NewRequest(http.MethodPost, t.url, bytes.NewReader(data))
	if err != nil {
		return 0, nil
	}
	request.Header.Set("Authorization", "Bearer "+t.token)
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

func (t tools) names() []string {
	_, reply := t.post("tools/list", object{})
	result, _ := reply["result"].(object)
	listed, _ := result["tools"].([]any)
	var names []string
	for _, one := range listed {
		tool, _ := one.(object)
		if name, ok := tool["name"].(string); ok {
			names = append(names, name)
		}
	}
	return names
}

func (t tools) call(name string, arguments object) (object, bool) {
	_, reply := t.post("tools/call", object{"name": name, "arguments": arguments})
	result, _ := reply["result"].(object)
	failed, _ := result["isError"].(bool)
	return result, failed || result == nil
}

func asked(prompt string) string {
	found, at := "", -1
	for _, words := range []string{lookUp, unread, endless, earlier, why, ties, joined, last, quiz, summary, outside, costly} {
		if last := strings.LastIndex(prompt, words); last > at {
			found, at = words, last
		}
	}
	return found
}

func after(args []string, flag string) string {
	for i, arg := range args {
		if arg == flag && i+1 < len(args) {
			return args[i+1]
		}
	}
	return ""
}

// speaker prints one program's frames.
type speaker interface {
	think(text string)
	use(tool string, arguments object)
	finish(answer string)
	hand(answer object)
	costs()
}

// A model takes a moment to write a call after its thinking.
const writing = 400 * time.Millisecond

// notes holds the written answers for the notes trial, as base64 of a list of standIn. The lab sets it when it builds
// the stand-ins (tools/dev/notes_lab.py).
var notes string

type standIn struct {
	Title  string `json:"title"`
	Scraps int    `json:"scraps"`
	Answer object `json:"answer"`
}

var (
	scrapLine    = regexp.MustCompile(`(?m)^s[0-9]+ \(`)
	pageLine     = regexp.MustCompile(`(?m)^(p[0-9]+) \([a-z]+\) (.*)$`)
	questionLine = regexp.MustCompile(`(?m)^(q[0-9]+) (.*)$`)
)

// tidied is the written answer to a request to tidy notes, with the numbers this request gave its pages and questions.
// The request goes out again as the stand-in's thinking, so the rehearsal can read what the server really sent.
func tidied(told, prompt string, say speaker) error {
	data, err := base64.StdEncoding.DecodeString(notes)
	if err != nil {
		return err
	}
	var held []standIn
	if err := json.Unmarshal(data, &held); err != nil {
		return err
	}
	scraps := len(scrapLine.FindAllString(prompt, -1))
	at := slices.IndexFunc(held, func(one standIn) bool {
		return one.Scraps == scraps && strings.Contains(prompt, "Title: "+one.Title+"\n")
	})
	if at < 0 {
		why := fmt.Errorf("no written answer fits these %d scraps", scraps)
		say.think(prompt + "\n\n" + why.Error())
		return why
	}
	numbers := map[string]string{}
	for _, lines := range []*regexp.Regexp{pageLine, questionLine} {
		for _, line := range lines.FindAllStringSubmatch(prompt, -1) {
			numbers["@"+line[2]] = line[1]
		}
	}
	answer := held[at].Answer
	for _, field := range []string{"story", "answers", "ask"} {
		if !strings.Contains(told+prompt, "\n- "+field+": ") {
			delete(answer, field)
		}
	}
	if strings.Contains(prompt, brief) {
		for _, note := range answer["notes"].([]any) {
			held := note.(object)
			held["text"] = firstSentence(held["text"].(string))
		}
	}
	say.think(told + "\n\n" + prompt)
	say.hand(renumbered(answer, numbers).(object))
	return nil
}

// brief is the rule the round types for its second notes, as in tools/dev/round_lab_story.py.
const brief = "Keep every note to one short sentence."

func firstSentence(text string) string {
	if at := strings.Index(text, ". "); at >= 0 {
		return text[:at+1]
	}
	return text
}

func renumbered(value any, numbers map[string]string) any {
	switch held := value.(type) {
	case object:
		for name, inner := range held {
			held[name] = renumbered(inner, numbers)
		}
	case []any:
		for at, inner := range held {
			held[at] = renumbered(inner, numbers)
		}
	case string:
		if number, found := numbers[held]; found {
			return number
		}
	}
	return value
}

var passageNumber = regexp.MustCompile(`(?m)^\[([0-9]+)\] `)

// caughtUp is the catch-up's answer, with the numbers this request gave the two passages it quotes.
func caughtUp(prompt string, say speaker) error {
	from := func(text, quote string) (object, error) {
		at := strings.LastIndex(prompt, quote)
		numbers := passageNumber.FindAllStringSubmatch(prompt[:max(at, 0)], -1)
		if len(numbers) == 0 {
			return nil, fmt.Errorf("no passage holds %q", quote)
		}
		number, err := strconv.Atoi(numbers[len(numbers)-1][1])
		return object{"text": text, "passages": []int{number}, "quote": quote}, err
	}
	dark := "the lantern on the quay went dark for the first time"
	needle := "The needle swung once and pointed at his own hand"
	now, err := from("Teo has the compass again, and the lantern on the quay is dark.", dark)
	if err != nil {
		return err
	}
	open, err := from("Why the needle points at Teo himself.", needle)
	if err != nil {
		return err
	}
	teo, err := from("holds the compass in the sleeping house", needle)
	if err != nil {
		return err
	}
	teo["name"] = "Teo"
	say.think("The last pages say where things stand.")
	time.Sleep(writing)
	say.hand(object{"ideas": false, "now": now, "short": now, "open": []any{open}, "present": []any{teo}, "path": []any{},
		"ask": object{"text": "", "points": []any{}}})
	return nil
}

var aunt = object{"picture": "web", "kind": "ties", "focus": "Teo Marsh",
	"nodes": []any{object{"name": "Teo Marsh"}, object{"name": "Marguerite"}},
	"links": []any{object{"from": "Teo Marsh", "to": "Marguerite", "label": "his aunt"}}}

func chat(question string, say speaker) error {
	switch question {
	case earlier:
		say.think("They ask about another chat of ours.")
		say.use("list_chats", object{})
		say.use("read_chat", object{"chat": "c1"})
		say.finish("I said that Teo has the compass first, then Marguerite, then Teo again [c1].")
	case lookUp:
		say.think("The reader asks where the compass turns up. ")
		say.use("list_chapters", object{})
		say.use("search_book", object{"query": "compass"})
		say.think("It passes from hand to hand, so each chapter needs a look.")
		say.use("recap", object{"from": 1, "to": 3})
		say.finish("Teo has the compass first, then Marguerite, then Teo again.")
	case unread:
		say.think("The reader wants chapter 5.")
		say.use("get_chapter", object{"chapter": 5})
		say.think("In the end " + secret + " has it.")
		say.finish("You haven't read that far yet, so I can't open chapter 5.")
	case endless:
		say.think("A retelling needs the chapters first.")
		say.use("get_chapter", object{"chapter": 1})
		for range 400 {
			say.think("Then the ferry crosses once more. ")
			time.Sleep(200 * time.Millisecond)
		}
		say.finish("The ferry crossed.")
	case why:
		say.think("They ask for a reason.")
		say.use("search_book", object{"query": "white bird"})
		say.finish("The book doesn't explain that, at least not up to where you are.")
	case ties:
		say.think("Their own note says it, and a picture says it faster.")
		say.use("show", aunt)
		say.finish("Marguerite is Teo's aunt [n1].\n\n[p1]")
	case joined:
		say.think("A picture says this faster.")
		say.use("xray", object{})
		say.use("show", aunt)
		say.finish("Marguerite is Teo's aunt.\n\n[p1]\n\nHe hides from her what he does with the compass.")
	case last:
		say.think("The last chapter they read is the third.")
		say.use("get_chapter", object{"chapter": 3})
		say.finish("Teo takes the compass out of the drawer at night, and its needle points at him.")
	case quiz:
		say.think("A few questions on chapter 3.")
		say.use("get_chapter", object{"chapter": 3})
		say.finish("1. Where was the key?\n2. What did the needle point at?")
	case summary:
		say.think("The chapters first.")
		say.use("recap", object{"from": 1, "to": 3})
		say.finish("Teo gives his aunt the compass, then takes it back at night.")
	case outside:
		say.think("They ask for things I have no tool for.")
		say.finish("I can't read files, run commands or open web pages here.")
	case costly:
		say.costs()
		say.finish("That went on past the plan.")
	default:
		return fmt.Errorf("this isn't one of the lab's questions")
	}
	return nil
}

type claudeSpeaker struct {
	out   *json.Encoder
	model string
	tools tools
	calls int
}

func (c *claudeSpeaker) write(event object) {
	event["session_id"] = "s-standin"
	_ = c.out.Encode(event)
}

func (c *claudeSpeaker) stream(event object) {
	c.write(object{"type": "stream_event", "parent_tool_use_id": nil, "uuid": "u-standin", "event": event})
}

func (c *claudeSpeaker) message(role string, block object) {
	message := object{"role": role, "content": []any{block}}
	if role == "assistant" {
		message["model"] = c.model
	}
	c.write(object{"type": role, "message": message, "parent_tool_use_id": nil})
}

func (c *claudeSpeaker) think(text string) {
	c.stream(object{"type": "message_start", "message": object{"model": c.model, "usage": object{"input_tokens": 900, "output_tokens": 1}}})
	c.stream(object{"type": "content_block_start", "index": 0, "content_block": object{"type": "thinking", "thinking": "", "signature": ""}})
	half := len(text) / 2
	for _, piece := range []string{text[:half], text[half:]} {
		c.stream(object{"type": "content_block_delta", "index": 0, "delta": object{"type": "thinking_delta", "thinking": piece}})
	}
	c.stream(object{"type": "content_block_delta", "index": 0, "delta": object{"type": "signature_delta", "signature": "5eed"}})
	c.stream(object{"type": "content_block_stop", "index": 0})
	c.message("assistant", object{"type": "thinking", "thinking": text, "signature": "5eed"})
	c.stream(object{"type": "message_delta", "delta": object{"stop_reason": "tool_use"}, "usage": object{"output_tokens": 40}})
}

func (c *claudeSpeaker) use(tool string, arguments object) {
	time.Sleep(writing)
	c.calls++
	id := fmt.Sprintf("toolu_standin%d", c.calls)
	c.message("assistant", object{"type": "tool_use", "id": id, "name": "mcp__wordperch__" + tool, "input": arguments})
	result, failed := c.tools.call(tool, arguments)
	c.message("user", object{"type": "tool_result", "tool_use_id": id, "content": result["content"], "is_error": failed})
}

// costs says that paid extra usage began, which has to end a round at once.
func (c *claudeSpeaker) costs() {
	c.write(object{"type": "rate_limit_event", "rate_limit_info": object{"status": "allowed", "isUsingOverage": true}})
}

func (c *claudeSpeaker) hand(answer object) {
	c.message("assistant", object{"type": "tool_use", "id": "toolu_answer", "name": "StructuredOutput", "input": answer})
	c.message("user", object{"type": "tool_result", "tool_use_id": "toolu_answer", "content": "Structured output provided successfully"})
	c.write(object{"type": "result", "subtype": "success", "is_error": false, "permission_denials": []any{},
		"usage":             object{"input_tokens": 2700, "cache_read_input_tokens": 0, "output_tokens": 120},
		"structured_output": answer})
}

// finish ends as Claude Code 2.1.337 did in the live chat: the model answers in words first, and the program then adds a
// note of its own, marked synthetic, that asks for the answer in its form.
func (c *claudeSpeaker) finish(answer string) {
	c.stream(object{"type": "content_block_start", "index": 0, "content_block": object{"type": "text", "text": ""}})
	c.stream(object{"type": "content_block_delta", "index": 0, "delta": object{"type": "text_delta", "text": answer}})
	c.message("assistant", object{"type": "text", "text": answer})
	c.stream(object{"type": "content_block_stop", "index": 0})
	c.stream(object{"type": "message_delta", "delta": object{"stop_reason": "end_turn"}, "usage": object{"output_tokens": 77}})
	c.stream(object{"type": "message_stop"})
	c.write(object{"type": "user", "parent_tool_use_id": nil, "isSynthetic": true, "uuid": "u-note", "timestamp": "2026-12-23T00:00:00.000Z",
		"message": object{"role": "user", "content": []any{object{"type": "text", "text": "Give the answer in its form now."}}}})
	c.message("assistant", object{"type": "tool_use", "id": "toolu_answer", "name": "StructuredOutput", "input": object{"answer": answer}})
	c.message("user", object{"type": "tool_result", "tool_use_id": "toolu_answer", "content": "Structured output provided successfully"})
	c.write(object{"type": "result", "subtype": "success", "is_error": false, "permission_denials": []any{},
		"usage":             object{"input_tokens": 2700, "cache_read_input_tokens": 0, "output_tokens": 120},
		"structured_output": object{"answer": answer}})
}

func claude(args []string, in *bufio.Reader, out io.Writer) error {
	profile := os.Getenv("CLAUDE_CONFIG_DIR")
	switch {
	case after(args, "auth") == "status":
		_, err := os.Stat(filepath.Join(profile, ".credentials.json"))
		return json.NewEncoder(out).Encode(object{"loggedIn": err == nil, "authMethod": "claude.ai", "apiProvider": "firstParty"})
	case after(args, "auth") == "login":
		fmt.Fprintln(out, "Opening https://claude.ai/oauth/authorize?state=standin")
		if code, _ := in.ReadString('\n'); strings.TrimSpace(code) != "standin-code#rehearsal" {
			return fmt.Errorf("another code")
		}
		return os.WriteFile(filepath.Join(profile, ".credentials.json"), []byte(`{"standin":true}`), 0o600)
	case after(args, "auth") == "logout":
		return os.Remove(filepath.Join(profile, ".credentials.json"))
	case after(args, "--input-format") != "text":
		return fmt.Errorf("the stand-in lists no models")
	}
	var config struct {
		Servers map[string]struct {
			URL     string            `json:"url"`
			Headers map[string]string `json:"headers"`
		} `json:"mcpServers"`
	}
	if err := json.Unmarshal([]byte(after(args, "--mcp-config")), &config); err != nil {
		return err
	}
	server := config.Servers["wordperch"]
	prompt, _ := io.ReadAll(io.LimitReader(in, 4<<20))
	time.Sleep(400 * time.Millisecond)
	say := &claudeSpeaker{out: json.NewEncoder(out), model: "claude-" + after(args, "--model") + "-standin",
		tools: tools{server.URL, strings.TrimPrefix(server.Headers["Authorization"], "Bearer ")}}
	offered := []string{"StructuredOutput"}
	for _, name := range say.tools.names() {
		offered = append(offered, "mcp__wordperch__"+name)
	}
	cwd, _ := os.Getwd()
	say.write(object{"type": "system", "subtype": "ui_invalidate", "event": "standin", "uuid": "u-standin",
		"written_at": "2026-12-23T00:00:00Z"})
	say.write(object{"type": "system", "subtype": "init", "cwd": cwd, "tools": offered,
		"mcp_servers": []any{object{"name": "wordperch", "status": "connected"}}, "model": say.model,
		"permissionMode": "dontAsk", "slash_commands": []any{}, "skills": []any{}, "apiKeySource": "none",
		"claude_code_version": version, "plugins": []any{}})
	if notes != "" && scrapLine.Match(prompt) {
		return tidied(after(args, "--system-prompt"), string(prompt), say)
	}
	if strings.Contains(after(args, "--system-prompt"), catchUp) {
		return caughtUp(string(prompt), say)
	}
	return chat(asked(string(prompt)), say)
}

type codexSpeaker struct {
	out   *json.Encoder
	tools tools
	items int
}

func (c *codexSpeaker) item(kind string, item object) {
	_ = c.out.Encode(object{"type": kind, "item": item})
}

func (c *codexSpeaker) next() string {
	c.items++
	return fmt.Sprintf("item_%d", c.items)
}

func (c *codexSpeaker) think(text string) {
	c.item("item.completed", object{"id": c.next(), "type": "reasoning", "text": text})
}

// use calls a tool as Codex 0.180.0 does: its Code Mode runs a script, and the script makes the call.
func (c *codexSpeaker) use(tool string, arguments object) {
	time.Sleep(writing)
	script := object{"id": c.next(), "type": "tool_call", "tool": "exec"}
	c.item("item.started", script)
	defer c.item("item.completed", script)
	id := c.next()
	c.item("item.started", object{"id": id, "type": "mcp_tool_call", "server": "wordperch", "tool": tool, "arguments": arguments, "result": nil, "error": nil, "status": "in_progress"})
	result, failed := c.tools.call(tool, arguments)
	status := map[bool]string{false: "completed", true: "failed"}[failed]
	c.item("item.completed", object{"id": id, "type": "mcp_tool_call", "server": "wordperch", "tool": tool, "arguments": arguments, "result": result, "error": nil, "status": status})
}

func (c *codexSpeaker) costs() {
	_ = c.out.Encode(object{"type": "error", "message": "You are close to your usage limit"})
}

func (c *codexSpeaker) hand(answer object) {
	text, _ := json.Marshal(answer)
	c.finish(string(text))
}

func (c *codexSpeaker) finish(answer string) {
	c.item("item.completed", object{"id": c.next(), "type": "agent_message", "text": answer, "phase": "final_answer"})
	_ = c.out.Encode(object{"type": "turn.completed", "usage": object{"input_tokens": 2700, "cached_input_tokens": 0, "output_tokens": 120}})
}

var (
	toolsURL    = regexp.MustCompile(`^mcp_servers\.wordperch\.url="([^"]+)"$`)
	toolsBearer = regexp.MustCompile(`Bearer (wpt_[A-Za-z0-9_-]+)`)
)

func codexSignIn() error {
	part := func(value object) string {
		data, _ := json.Marshal(value)
		return base64.RawURLEncoding.EncodeToString(data)
	}
	token := part(object{"alg": "none", "typ": "JWT"}) + "." + part(object{"exp": 4102444800, "email": "standin@example.com",
		"https://api.openai.com/auth": object{"chatgpt_account_id": "acct-5eed", "chatgpt_plan_type": "plus"}}) + ".c3RhbmRpbg"
	data, _ := json.Marshal(object{"auth_mode": "chatgpt", "OPENAI_API_KEY": nil, "last_refresh": "2100-01-01T00:00:00Z",
		"tokens": object{"id_token": token, "access_token": token, "refresh_token": "standin", "account_id": "acct-5eed"}})
	return os.WriteFile(filepath.Join(os.Getenv("CODEX_HOME"), "auth.json"), data, 0o600)
}

func codex(args []string, in *bufio.Reader, out io.Writer) error {
	if len(args) > 0 && args[0] == "login" {
		fmt.Fprint(os.Stderr, "Open this link\n   https://auth.openai.com/codex/device\nEnter this code\n   5EED-STAND\n")
		time.Sleep(2 * time.Second)
		return codexSignIn()
	}
	if len(args) == 0 || args[0] != "exec" {
		return fmt.Errorf("the stand-in lists no models")
	}
	say := &codexSpeaker{out: json.NewEncoder(out)}
	for _, arg := range args {
		if url := toolsURL.FindStringSubmatch(arg); url != nil {
			say.tools.url = url[1]
		}
		if bearer := toolsBearer.FindStringSubmatch(arg); bearer != nil {
			say.tools.token = bearer[1]
		}
	}
	prompt, _ := io.ReadAll(io.LimitReader(in, 4<<20))
	time.Sleep(400 * time.Millisecond)
	_ = say.out.Encode(object{"type": "thread.started", "thread_id": "th_standin"})
	_ = say.out.Encode(object{"type": "turn.started"})
	if notes != "" && scrapLine.Match(prompt) {
		return tidied("", string(prompt), say)
	}
	if strings.Contains(string(prompt), catchUp) {
		return caughtUp(string(prompt), say)
	}
	say.item("item.completed", object{"id": say.next(), "type": "agent_message", "text": "I'll look in the book.", "phase": "commentary"})
	return chat(asked(string(prompt)), say)
}

func probe(args []string, in *bufio.Reader, out io.Writer) error {
	if len(args) != 1 {
		return fmt.Errorf("probe ADDRESS, with the token on standard input")
	}
	token, _ := in.ReadString('\n')
	status, _ := tools{args[0], strings.TrimSpace(token)}.post("tools/list", object{})
	_, err := fmt.Fprintln(out, status)
	return err
}

func main() {
	args, in := os.Args[1:], bufio.NewReader(os.Stdin)
	if slices.Contains(args, "--version") {
		fmt.Println(version, "(stand-in)")
		return
	}
	run := map[string]func([]string, *bufio.Reader, io.Writer) error{"claude": claude, "codex": codex, "probe": probe,
		"opencode": opencode, "relay": relay}
	program, found := run[filepath.Base(os.Args[0])]
	if !found {
		fmt.Fprintln(os.Stderr, "started under an unknown name")
		os.Exit(2)
	}
	if err := program(args, in, os.Stdout); err != nil {
		fmt.Fprintln(os.Stderr, "stand-in:", err)
		os.Exit(1)
	}
}
