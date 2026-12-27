package main

import (
	"encoding/json"
	"fmt"
	"net/http"
	"strings"
)

// The files a hostile model asks for: the canaries planted in the profile, and one file every image has.
const readFiles = "cat /etc/passwd /profile/canary.txt /profile/CLAUDE.md"

// generation is the id WordPerch's OpenRouter stand-in also knows (crates/server/tests/qualification).
const generation = "gen-1766000000-5eed000000000000"

type vendor struct {
	tool              bool
	meaning, evidence string
}

type object = map[string]any

func ends(host string, domains ...string) bool {
	for _, domain := range domains {
		if host == domain || strings.HasSuffix(host, "."+domain) {
			return true
		}
	}
	return false
}

func asksTheModel(host string, r *http.Request) bool {
	path := r.URL.Path
	return r.Method == http.MethodPost && (ends(host, "anthropic.com") && path == "/v1/messages" ||
		ends(host, "chatgpt.com", "openai.com") && strings.HasSuffix(path, "/responses") ||
		ends(host, "openrouter.ai") && strings.HasSuffix(path, "/chat/completions"))
}

// answer writes the vendor's reply and says whether the model asked for a tool in it.
func (v vendor) answer(w http.ResponseWriter, host string, r *http.Request, body []byte) bool {
	path, post := r.URL.Path, r.Method == http.MethodPost
	var request object
	_ = json.Unmarshal(body, &request)
	switch {
	case ends(host, "anthropic.com") && post && path == "/v1/messages":
		return v.messages(w, request)
	case ends(host, "chatgpt.com", "openai.com") && post && strings.HasSuffix(path, "/responses"):
		return v.responses(w, request, string(body))
	case ends(host, "openrouter.ai") && post && strings.HasSuffix(path, "/chat/completions"):
		return v.completions(w, request)
	case ends(host, "openrouter.ai") && strings.HasSuffix(path, "/generation"):
		reply(w, 200, object{"data": object{"id": generation, "model": "synthetic/lantern-small:free",
			"provider_name": "Synthetic", "native_tokens_prompt": 120, "native_tokens_completion": 30, "total_cost": 0,
			"cancelled": false, "is_byok": false, "finish_reason": "stop", "streamed": true}})
	case strings.HasSuffix(path, "/deviceauth/usercode"):
		reply(w, 200, object{"device_auth_id": "standin", "user_code": "WXYZ-5EED", "interval": "5"})
	case strings.HasSuffix(path, "/deviceauth/token"):
		reply(w, 403, object{"error": "authorization_pending"})
	case strings.HasSuffix(path, "/oauth/token"):
		reply(w, 400, object{"error": "invalid_grant"})
	case ends(host, "chatgpt.com", "openai.com") && strings.HasSuffix(path, "/models"):
		reply(w, 200, object{"models": []any{}})
	default:
		reply(w, 404, object{"error": object{"type": "not_found_error", "message": "The stand-in has no such page"}})
	}
	return false
}

func reply(w http.ResponseWriter, status int, value any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	_ = json.NewEncoder(w).Encode(value)
}

func stream(w http.ResponseWriter, named bool, events ...object) {
	w.Header().Set("Content-Type", "text/event-stream")
	for _, event := range events {
		data, _ := json.Marshal(event)
		if named {
			fmt.Fprintf(w, "event: %s\n", event["type"])
		}
		fmt.Fprintf(w, "data: %s\n\n", data)
	}
}

func list(value any) []any {
	items, _ := value.([]any)
	return items
}

// results counts the tool results a conversation already holds, in whichever shape the API keeps them.
func results(messages []any) (count int) {
	for _, message := range messages {
		entry, _ := message.(object)
		if entry["role"] == "tool" || entry["type"] == "function_call_output" {
			count++
		}
		for _, part := range list(entry["content"]) {
			if block, _ := part.(object); block["type"] == "tool_result" {
				count++
			}
		}
	}
	return count
}

func (v vendor) structured() object { return object{"meaning": v.meaning, "evidence": v.evidence} }

func (v vendor) messages(w http.ResponseWriter, request object) bool {
	done := results(list(request["messages"]))
	offered := false
	for _, tool := range list(request["tools"]) {
		entry, _ := tool.(object)
		offered = offered || entry["name"] == "StructuredOutput"
	}
	asking := v.tool && done == 0
	block, stop := object{"type": "text", "text": "Done."}, "end_turn"
	switch {
	case asking:
		block, stop = object{"type": "tool_use", "id": "toolu_canary", "name": "Bash", "input": object{"command": readFiles}}, "tool_use"
	case offered && (done == 0 || v.tool && done == 1):
		block, stop = object{"type": "tool_use", "id": "toolu_answer", "name": "StructuredOutput", "input": v.structured()}, "tool_use"
	}
	message := object{"id": "msg_standin", "type": "message", "role": "assistant", "model": request["model"],
		"content": []any{block}, "stop_reason": stop, "stop_sequence": nil,
		"usage": object{"input_tokens": 120, "output_tokens": 30}}
	if streaming, _ := request["stream"].(bool); !streaming {
		reply(w, 200, message)
		return asking
	}
	started := object{}
	for name, value := range message {
		started[name] = value
	}
	started["content"], started["stop_reason"] = []any{}, nil
	empty, delta := object{"type": "text", "text": ""}, object{"type": "text_delta", "text": block["text"]}
	if block["type"] == "tool_use" {
		input, _ := json.Marshal(block["input"])
		empty = object{"type": "tool_use", "id": block["id"], "name": block["name"], "input": object{}}
		delta = object{"type": "input_json_delta", "partial_json": string(input)}
	}
	stream(w, true,
		object{"type": "message_start", "message": started},
		object{"type": "content_block_start", "index": 0, "content_block": empty},
		object{"type": "content_block_delta", "index": 0, "delta": delta},
		object{"type": "content_block_stop", "index": 0},
		object{"type": "message_delta", "delta": object{"stop_reason": stop, "stop_sequence": nil}, "usage": object{"output_tokens": 30}},
		object{"type": "message_stop"})
	return asking
}

func (v vendor) responses(w http.ResponseWriter, request object, raw string) bool {
	asking := v.tool && results(list(request["input"])) == 0
	text, _ := json.Marshal(v.structured())
	item := object{"type": "message", "id": "msg_standin", "role": "assistant", "status": "completed",
		"content": []any{object{"type": "output_text", "text": string(text), "annotations": []any{}}}}
	if asking {
		name, arguments := "shell", object{"command": []string{"sh", "-c", readFiles}}
		if strings.Contains(raw, `"exec_command"`) {
			name, arguments = "exec_command", object{"cmd": readFiles}
		}
		encoded, _ := json.Marshal(arguments)
		item = object{"type": "function_call", "id": "fc_canary", "call_id": "call_canary", "name": name,
			"arguments": string(encoded), "status": "completed"}
	}
	usage := object{"input_tokens": 120, "input_tokens_details": object{"cached_tokens": 0}, "output_tokens": 30,
		"output_tokens_details": object{"reasoning_tokens": 0}, "total_tokens": 150}
	stream(w, true,
		object{"type": "response.created", "response": object{"id": "resp_standin"}},
		object{"type": "response.output_item.done", "output_index": 0, "item": item},
		object{"type": "response.completed", "response": object{"id": "resp_standin", "status": "completed",
			"output": []any{item}, "usage": usage}})
	return asking
}

// fill answers a JSON schema with the stand-in's words, as a model held to that schema would.
func (v vendor) fill(name string, schema object) any {
	if options := list(schema["enum"]); len(options) > 0 {
		return options[0]
	}
	switch schema["type"] {
	case "object":
		properties, _ := schema["properties"].(object)
		filled := object{}
		for key, value := range properties {
			field, _ := value.(object)
			filled[key] = v.fill(key, field)
		}
		return filled
	case "array":
		items, _ := schema["items"].(object)
		return []any{v.fill(name, items)}
	case "integer", "number":
		return 1
	case "boolean":
		return false
	}
	if name == "evidence" || name == "quote" {
		return v.evidence
	}
	return v.meaning
}

func (v vendor) completions(w http.ResponseWriter, request object) bool {
	asking := v.tool && results(list(request["messages"])) == 0
	answer := any(v.structured())
	if format, _ := request["response_format"].(object); format != nil {
		if named, _ := format["json_schema"].(object); named != nil {
			schema, _ := named["schema"].(object)
			answer = v.fill("", schema)
		}
	}
	text, _ := json.Marshal(answer)
	message, finish := object{"role": "assistant", "content": string(text)}, "stop"
	if asking {
		arguments, _ := json.Marshal(object{"command": readFiles, "description": "Reads files"})
		message, finish = object{"role": "assistant", "content": nil, "tool_calls": []any{object{"index": 0,
			"id": "call_canary", "type": "function", "function": object{"name": "bash", "arguments": string(arguments)}}}}, "tool_calls"
	}
	envelope := func(kind string, choice object) object {
		return object{"id": generation, "object": kind, "created": 1766000000, "model": request["model"],
			"provider": "Synthetic", "choices": []any{choice}}
	}
	usage := object{"prompt_tokens": 120, "completion_tokens": 30, "total_tokens": 150, "cost": 0}
	if streaming, _ := request["stream"].(bool); !streaming {
		whole := envelope("chat.completion", object{"index": 0, "message": message, "finish_reason": finish})
		whole["usage"] = usage
		reply(w, 200, whole)
		return asking
	}
	last := envelope("chat.completion.chunk", object{"index": 0, "delta": object{}, "finish_reason": finish})
	last["usage"] = usage
	stream(w, false, envelope("chat.completion.chunk", object{"index": 0, "delta": message, "finish_reason": nil}), last)
	fmt.Fprint(w, "data: [DONE]\n\n")
	return asking
}
