// Command terminal runs a program that only talks inside its own terminal screen, and gives that screen a sound device
// (#320). It is the first process of a reader's container. The program runs unmodified in a pseudo-terminal below it,
// and WordPerch talks to this command with one JSON message per line, in and out.
//
// The container has no sound hardware. A terminal program finds a microphone and a speaker by starting the standard
// PulseAudio tools, parec and paplay, so this command stands on the program's PATH under those names. It also answers
// to sh, which such a program uses to run its status command and its hooks; it runs nothing else. The hooks, in guard.go,
// say which tools the program may use.
//
// Everything about one program is in the description WordPerch passes, which comes from a plugin's manifest: the keys
// that may be typed, the words to look for and the status command. Nothing else is ever typed. Usage:
//
//	terminal DESCRIPTION PROGRAM [ARGUMENT...]
package main

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"time"
)

const (
	// Where the program finds its tools, and where they find this command. /tmp is the container's own memory.
	home       = "/tmp/wordperch-terminal"
	statusTool = "sh"

	startKey, stopKey = "start", "stop"
	escape            = "\x1b"
)

// Description is what a plugin's manifest says about a terminal program.
type Description struct {
	Version  string            `json:"version"`
	Keys     map[string]string `json:"keys"`
	Status   Status            `json:"status"`
	Phrases  Phrases           `json:"phrases"`
	Record   []string          `json:"record"`
	Play     []string          `json:"play"`
	Patience int               `json:"patienceSeconds"`
	// Pages are the screens the program may show before it is ready, and Answer is the reader's own answer to the one
	// that asks for it. Without an answer that page is left alone.
	Pages  []Page `json:"pages"`
	Answer *bool  `json:"answer"`
	// Guard is there when the program's settings hold the hooks of guard.go, which must then run.
	Guard *Guarded `json:"guard"`
	// Transcripts is there when the program's status names another folder than the one it writes to.
	Transcripts *Folders `json:"transcripts"`
}

// Folders are a part of the path the status tells and what stands there instead. Antigravity CLI 1.5.29 tells the
// folder of another of Google's programs.
type Folders struct {
	Told    string `json:"told"`
	Written string `json:"written"`
}

// Guarded says how to tell that the hooks are in use: Calls is where a line of the transcript lists the tools the model
// called.
type Guarded struct {
	Calls string `json:"calls"`
	// Log is the program's own log, below its home folder, and Loaded what it writes there once it has read the hooks.
	Log    string `json:"log"`
	Loaded string `json:"loaded"`
}

// Status is the command the program runs whenever its state changes, with that state as JSON on standard input, and
// where in the JSON each thing is.
type Status struct {
	Command    string `json:"command"`
	State      string `json:"state"`
	Version    string `json:"version"`
	Asking     string `json:"asking,omitempty"`
	Transcript string `json:"transcript,omitempty"`
}

// Phrases are the program's exact words, for what its status doesn't say.
type Phrases struct {
	Started []string `json:"started"`
	Stopped []string `json:"stopped"`
	Refused []string `json:"refused"`
}

func describe(text string) (Description, error) {
	var d Description
	if err := json.Unmarshal([]byte(text), &d); err != nil {
		return d, errors.New("the description is not valid")
	}
	if d.Keys["start"] == "" || d.Keys["stop"] == "" || d.Status.Command == "" || d.Status.State == "" ||
		len(d.Record) == 0 || len(d.Play) == 0 || len(d.Phrases.Started) == 0 || d.Patience < 1 {
		return d, errors.New("the description leaves something out")
	}
	for _, page := range d.Pages {
		if err := page.check(); err != nil {
			return d, err
		}
		if page.Box != nil {
			page.Box.Button = unframed(page.Box.Button)
			for i, other := range page.Box.Others {
				page.Box.Others[i] = unframed(other)
			}
		}
	}
	for _, tool := range slices.Concat(d.Record, d.Play) {
		if tool == statusTool || tool != filepath.Base(tool) || tool == "." {
			return d, fmt.Errorf("%q can't be a sound tool", tool)
		}
	}
	d.approvesNothing()
	return d, nil
}

// approvesNothing makes sure that no key but the start can hold Enter, which takes the first line of a prompt: yes.
func (d Description) approvesNothing() {
	for name, text := range d.Keys {
		if name != startKey && strings.ContainsAny(text, "\r\n") {
			delete(d.Keys, name)
		}
	}
	d.Keys[stopKey] = escape
}

func (d Description) tools() []string { return slices.Concat(d.Record, d.Play, []string{statusTool}) }

func fail(err error) {
	fmt.Fprintln(os.Stderr, "terminal:", err)
	os.Exit(1)
}

func main() {
	if name := filepath.Base(os.Args[0]); name != "terminal" {
		os.Exit(tool(socketBeside(os.Args[0]), name, os.Args[1:]))
	}
	if len(os.Args) < 3 {
		fail(errors.New("usage: terminal DESCRIPTION PROGRAM [ARGUMENT...]"))
	}
	d, err := describe(os.Args[1])
	if err != nil {
		fail(err)
	}
	folder := home
	if chosen := os.Getenv("WORDPERCH_TERMINAL_FOLDER"); chosen != "" {
		folder = chosen
	}
	code, err := serve(d, folder, os.Args[2:], os.Stdin, os.Stdout)
	if err != nil {
		fail(err)
	}
	os.Exit(code)
}

// socketBeside finds the socket next to the folder this command was started from under a tool's name.
func socketBeside(started string) string {
	if path, err := exec.LookPath(started); err == nil {
		started = path
	}
	if !filepath.IsAbs(started) {
		return filepath.Join(home, "socket")
	}
	return filepath.Join(filepath.Dir(filepath.Dir(started)), "socket")
}

func seconds(n int) time.Duration { return time.Duration(n) * time.Second }

// stretch multiplies how long the program may take before something counts as missing. Only the tests set it, when they
// build this command: a busy build machine starts a program slowly. It changes nothing about the sound.
var stretch = "1"

func allowed(limit time.Duration) time.Duration {
	times, err := strconv.Atoi(stretch)
	if err != nil {
		return limit
	}
	return time.Duration(times) * limit
}
