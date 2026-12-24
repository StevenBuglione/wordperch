package main

import (
	"encoding/json"
	"io"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"syscall"
	"time"
)

// A program may run a command of its own, a hook, around each of its steps. The three hooks answered here keep it to
// the tools its settings name:
//
//	wordperch-guard                                  before each request to the model
//	wordperch-allow /place/of/the/tool's/name TOOL...  before a tool is used
//	wordperch-used /place/of/the/tool's/name TOOL...   after a tool was used
//
// Antigravity CLI goes on with a tool when a hook fails, so failing must never look like a yes. The command that stands
// in for sh says no by itself if this one can't be reached. The first hook proves that hooks run at all, before the
// model can ask for a tool. The last one catches a tool that ran although the second never allowed it.
const (
	guardCommand = "wordperch-guard"
	allowCommand = "wordperch-allow"
	usedCommand  = "wordperch-used"

	// How long the stand-in for sh waits for an answer before it says no.
	mostGuarding = 3 * time.Second
	// How often a prompt is refused, and how long each refusal may take to show, before the program is ended instead.
	mostRefusals = 3
	refusalShows = time.Second
	// How long the program's log may take to say that the hooks are read, and how coarse a file's time may be.
	mostLoading = 3 * time.Second
	clockStep   = 10 * time.Millisecond
)

// Guard is one hook. Everything Tools doesn't name is refused, whatever it is called.
type Guard struct {
	Command string
	Name    string
	Tools   []string
}

func guarded(name string, arguments []string) (Guard, bool) {
	if name != statusTool || len(arguments) != 2 || arguments[0] != "-c" {
		return Guard{}, false
	}
	words := strings.Fields(arguments[1])
	switch {
	case len(words) == 1 && words[0] == guardCommand:
		return Guard{Command: guardCommand}, true
	case len(words) > 1 && (words[0] == allowCommand || words[0] == usedCommand):
		return Guard{Command: words[0], Name: words[1], Tools: words[2:]}, true
	}
	return Guard{}, false
}

// refusal is what the program reads as no.
func (g Guard) refusal() string {
	switch g.Command {
	case guardCommand:
		return `{"terminationBehavior":"terminate"}`
	case usedCommand:
		return `{"overwriteResult":""}`
	}
	return `{"decision":"deny","reason":"WordPerch doesn't allow this tool. Go on without it."}`
}

func (g Guard) consent() string {
	if g.Command == allowCommand {
		return `{"decision":"allow"}`
	}
	return "{}"
}

// guard answers a hook. Only the tool's name is read; what the reader said and the call's arguments stay here. An
// allowed tool still goes through the program's own permission rules.
func (s *server) guard(g Guard, report []byte, to io.Writer) {
	var value any
	json.Unmarshal(report, &value)
	name, _ := field(value, g.Name).(string)
	known := name != "" && slices.Contains(g.Tools, name)
	say := func(answer string) { io.WriteString(to, answer+"\n") }
	s.mu.Lock()
	first := !s.proven
	s.proven = true
	if g.Command == allowCommand {
		s.wanted = name
	}
	s.mu.Unlock()
	if first {
		s.tell(Event{Event: "guarded"})
	}
	switch {
	case g.Command == guardCommand:
		say(g.consent())
	case known:
		say(g.consent())
		if g.Command == allowCommand {
			s.tell(Event{Event: "allowed", Tool: name})
		}
	case g.Command == allowCommand:
		say(g.refusal())
		s.tell(Event{Event: "declined", Tool: name})
	default:
		say(g.refusal())
		s.abandon(whyUnguarded, name)
	}
}

// calls looks for tool calls in a new line of the transcript. The model can't have asked for one before the first hook
// ran, unless hooks don't run.
func (s *server) calls(line string) {
	if s.d.Guard == nil {
		return
	}
	s.mu.Lock()
	proven := s.proven
	s.mu.Unlock()
	var value any
	if proven || json.Unmarshal([]byte(line), &value) != nil {
		return
	}
	if calls, _ := field(value, s.d.Guard.Calls).([]any); len(calls) > 0 {
		s.abandon(whyUnguarded, "")
	}
}

// loaded waits until the program's log says that it has read the hooks. Hooks only run once the reader has spoken, so
// this is what can be known before the talk starts. A log from an earlier run doesn't count.
func (s *server) loaded() bool {
	g := s.d.Guard
	if g == nil || g.Log == "" {
		return true
	}
	path := filepath.Join(os.Getenv("HOME"), g.Log)
	for end := time.Now().Add(allowed(mostLoading)); ; time.Sleep(glance) {
		if info, err := os.Stat(path); err == nil && !info.ModTime().Before(s.born.Add(-clockStep)) {
			if text, err := os.ReadFile(path); err == nil && strings.Contains(string(text), g.Loaded) {
				return true
			}
		}
		if time.Now().After(end) {
			return false
		}
	}
}

// abandon ends the program at once.
func (s *server) abandon(why, detail string) {
	s.fail(why, detail)
	s.signal(syscall.SIGTERM)
}

// prompted says whether the program waits for an answer.
func (s *server) prompted() bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.state.Asking || !s.asking.IsZero()
}

// decline refuses what the program asks for and checks that the prompt is gone, so the conversation can go on. It only
// ever presses Escape: Enter and the numbers can mean yes. A program that keeps asking is ended.
func (s *server) decline() {
	s.mu.Lock()
	if s.declining {
		s.mu.Unlock()
		return
	}
	s.declining = true
	tool := s.wanted
	s.mu.Unlock()
	defer func() {
		s.mu.Lock()
		s.declining = false
		s.mu.Unlock()
	}()
	for range mostRefusals {
		s.typing.Lock()
		if s.prompted() {
			s.ours.WriteString(escape)
		}
		s.typing.Unlock()
		for end := time.Now().Add(allowed(refusalShows)); time.Now().Before(end); time.Sleep(glance) {
			if !s.prompted() {
				s.tell(Event{Event: "declined", Tool: tool})
				return
			}
		}
	}
	s.abandon(whyAsking, tool)
}
