package main

import (
	"bufio"
	"encoding/json"
	"io"
	"math"
	"net"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"
)

// The tests run the real command and the stand-in program as their own processes. patient waits so long before it calls
// something missing that no busy build machine gets there; hasty is for the tests that are about giving up. What the
// device does to sound is tested in device_test.go, on a clock that doesn't depend on the machine.
var patient, hasty, talker string

func TestMain(m *testing.M) {
	folder, err := os.MkdirTemp("", "terminal")
	if err != nil {
		panic(err)
	}
	build := func(name, from, stretch string) string {
		path := filepath.Join(folder, name)
		out, err := exec.Command("go", "build", "-buildvcs=false", "-ldflags=-X main.stretch="+stretch, "-o", path, from).CombinedOutput()
		if err != nil {
			panic(string(out))
		}
		return path
	}
	patient, hasty, talker = build("terminal", ".", "20"), build("hasty/terminal", ".", "4"), build("talkerstub", "../talkerstub", "1")
	code := m.Run()
	os.RemoveAll(folder)
	os.Exit(code)
}

func description() Description {
	return Description{
		Version:  "9.9.9",
		Keys:     map[string]string{"start": "/voice live\r", "stop": "\x1b", "talkOver": "\x0f"},
		Status:   Status{Command: "wordperch-status", State: "/agent_state", Version: "/version", Asking: "/tool_confirmation_pending", Transcript: "/transcript_path"},
		Phrases:  Phrases{Started: []string{"Started voice chat"}, Stopped: []string{"Stopped voice chat"}, Refused: []string{"Live mode isn't available in this session."}},
		Record:   []string{"parec"},
		Play:     []string{"paplay"},
		Patience: 2,
		Guard:    &Guarded{Calls: "/tool_calls"},
	}
}

type call struct {
	t      *testing.T
	in     io.WriteCloser
	events chan Event
	gone   chan struct{}
	run    *exec.Cmd
	log    string
	all    []Event
	// answers is how many answers were heard to their end.
	answers int
}

func dial(t *testing.T, mode string, d Description, more ...string) *call {
	t.Helper()
	return dialWith(t, patient, mode, d, more...)
}

func dialWith(t *testing.T, command, mode string, d Description, more ...string) *call {
	t.Helper()
	folder := t.TempDir()
	text, _ := json.Marshal(d)
	run := exec.Command(command, string(text), talker)
	run.Env = append(os.Environ(), "TALKER_MODE="+mode, "TALKER_LOG="+folder+"/log", "TALKER_STATUS=wordperch-status",
		"TALKER_TRANSCRIPT="+folder+"/brain/transcript.jsonl", "WORDPERCH_TERMINAL_FOLDER="+folder+"/w")
	run.Env = append(run.Env, more...)
	run.Stderr = os.Stderr
	in, _ := run.StdinPipe()
	out, _ := run.StdoutPipe()
	if err := run.Start(); err != nil {
		t.Fatal(err)
	}
	c := &call{t: t, in: in, events: make(chan Event, 4096), gone: make(chan struct{}), run: run, log: folder + "/log"}
	go func() {
		lines := bufio.NewScanner(out)
		lines.Buffer(nil, 1<<20)
		for lines.Scan() {
			var e Event
			json.Unmarshal(lines.Bytes(), &e)
			c.events <- e
		}
		run.Wait()
		close(c.events)
		close(c.gone)
	}()
	t.Cleanup(func() {
		in.Close()
		select {
		case <-c.gone:
		case <-time.After(patience):
			run.Process.Kill()
			t.Error("the command outlived its conversation")
		}
	})
	return c
}

// How long a test waits before it calls something missing. It is longer than the patient command ever waits, so that
// the command says what is missing.
const patience = 2 * time.Minute

func (c *call) send(o Order) {
	line, _ := json.Marshal(o)
	c.in.Write(append(line, '\n'))
}

func (c *call) until(what string, found func(Event) bool) Event {
	c.t.Helper()
	limit := time.After(patience)
	if i := slices.IndexFunc(c.all, func(e Event) bool { return e.Event == "failed" && found(e) }); i >= 0 {
		return c.all[i]
	}
	for {
		select {
		case e, open := <-c.events:
			if !open {
				c.t.Fatalf("the program ended before %s", what)
			}
			c.all = append(c.all, e)
			if found(e) {
				return e
			}
		case <-limit:
			c.t.Fatalf("no %s", what)
		}
	}
}

func is(event string) func(Event) bool { return func(e Event) bool { return e.Event == event } }

func (c *call) begin() {
	c.t.Helper()
	c.until("idle state", func(e Event) bool { return e.Event == "state" && e.State == "idle" })
	c.send(Order{Do: "press", Key: "start"})
	voice, microphone := false, false
	c.until("voice and a microphone, in either order", func(e Event) bool {
		voice = voice || e.Event == "voice" && e.On
		microphone = microphone || e.Event == "tool" && e.Tool == "parec"
		return voice && microphone
	})
}

func tone(frequency int, length time.Duration) []float64 {
	out := make([]float64, samples(length, ourRate))
	for i := range out {
		out[i] = 0.3 * math.Sin(2*math.Pi*float64(frequency)*float64(i)/ourRate)
	}
	return out
}

// say hands over a whole sentence at once. It must fit in what the device keeps waiting, so nothing is dropped and no
// late piece leaves a hole.
func (c *call) say(frequency int, length time.Duration) {
	c.t.Helper()
	if length > mostWaiting {
		c.t.Fatalf("%v is more than the device keeps", length)
	}
	pcm, _ := ours.bytes(tone(frequency, length))
	c.send(Order{Do: "sound", Pcm: pcm})
}

// The stand-in answers a short sentence with as much sound, and a long one with ten times as much.
const short, long = 300 * time.Millisecond, 400 * time.Millisecond

// answer collects the next answer until every sample the program played has arrived. A busy machine may stretch it, or
// break it in two, but not change it.
func (c *call) answer() []float64 {
	c.t.Helper()
	voice, speaking := []float64{}, true
	whole := func() bool {
		said := c.logged("speaks")
		if len(said) <= c.answers {
			return false
		}
		rate := said[c.answers]["rate"].(float64)
		// A resampler holds back the last few samples.
		return float64(len(voice)) >= said[c.answers]["samples"].(float64)*ourRate/rate-4*reach
	}
	for speaking || !whole() {
		e := c.until("the rest of the answer", func(e Event) bool { return e.Event == "speaking" || e.Event == "sound" })
		if e.Event == "speaking" {
			speaking = e.On
		}
		heard, _ := ours.mono(e.Pcm)
		voice = append(voice, heard...)
	}
	c.answers++
	c.wrote("spoke", c.answers)
	return voice
}

// wrote waits until the stand-in has logged something so many times.
func (c *call) wrote(what string, times int) {
	c.t.Helper()
	for limit := time.Now().Add(patience); len(c.logged(what)) < times; time.Sleep(10 * time.Millisecond) {
		if time.Now().After(limit) {
			c.t.Fatalf("the program logged %q %d times, not %d", what, len(c.logged(what)), times)
		}
	}
}

// pitch counts whole waves over the samples they took. A wave has to go well below the middle first: the ringing a
// resampler leaves around a tone doesn't count.
func pitch(voice []float64, rate int) float64 {
	waves, first, last, below := -1, 0, 0, false
	for i, value := range voice {
		if below = below || value < -0.05; below && value >= 0 {
			if waves++; waves == 0 {
				first = i
			}
			last, below = i, false
		}
	}
	if waves < 1 {
		return 0
	}
	return float64(waves) * float64(rate) / float64(last-first)
}

func (c *call) logged(what string) []map[string]any {
	data, _ := os.ReadFile(c.log)
	found := []map[string]any{}
	for _, line := range strings.Split(string(data), "\n") {
		var one map[string]any
		if json.Unmarshal([]byte(line), &one) == nil && one["what"] == what {
			found = append(found, one)
		}
	}
	return found
}

// isTone checks an answer's pitch. The stand-in heard the question at 16 000 samples a second, so both ways count.
func isTone(t *testing.T, voice []float64, frequency int) {
	t.Helper()
	if got, want := pitch(voice, ourRate), float64(frequency); math.Abs(got-want) > want*0.005 {
		t.Fatalf("heard %.1f Hz, not %.0f", got, want)
	}
}

func TestAWholeConversationGoesThroughTheTerminal(t *testing.T) {
	t.Parallel()
	c := dial(t, "", description())
	c.begin()
	for _, frequency := range []int{440, 700} {
		c.say(frequency, short)
		isTone(t, c.answer(), frequency)
	}
	lines := []string{}
	for _, e := range c.all {
		if e.Event == "transcript" {
			lines = append(lines, e.Line)
		}
	}
	for len(lines) < 4 {
		lines = append(lines, c.until("line of the transcript", is("transcript")).Line)
	}
	if !strings.Contains(lines[0], "tone 440") || !strings.Contains(lines[3], "You said tone 700") {
		t.Fatalf("transcript %q", lines)
	}
	for i, instructed := range map[int]bool{0: true, 2: false} {
		if strings.Contains(lines[i], "voice_instructions") != instructed || !strings.Contains(lines[i], "talker_agent_context") {
			t.Fatalf("the program doesn't write this as Antigravity CLI does: %q", lines[i])
		}
	}
	c.send(Order{Do: "press", Key: "stop"})
	for _, e := range c.all {
		if strings.Contains(e.Line+strings.Join(e.Arguments, ""), "reader@example.com") {
			t.Fatal("the reader's address left the container")
		}
	}
	c.in.Close()
	<-c.gone
	typed := []any{}
	for _, one := range c.logged("typed") {
		typed = append(typed, one["text"])
	}
	if !slices.Equal(typed, []any{"/voice live"}) {
		t.Fatalf("typed %q", typed)
	}
	if len(c.logged("shell")) != 0 {
		t.Fatal("the program got a shell")
	}
	if len(c.logged("quit")) != 1 || c.run.ProcessState.ExitCode() != 0 {
		t.Fatal("the program was not asked to quit")
	}
}

// Enter takes the first line of a prompt, which allows what the program asks for. So no key but the start holds one,
// whatever WordPerch passes, and a stop refuses what is still asked for.
func TestAStopNeverApprovesAShellCommandTheProgramAsksFor(t *testing.T) {
	t.Parallel()
	for name, ends := range map[string]func(*call){
		"stopped by WordPerch": func(c *call) { c.send(Order{Do: "press", Key: "stop"}) },
		"closed by WordPerch":  func(*call) {},
	} {
		t.Run(name, func(t *testing.T) {
			t.Parallel()
			d := description()
			d.Keys["stop"] = "/voice stop\r"
			c := dialWith(t, hasty, "asks-on", d)
			c.until("idle state", func(e Event) bool { return e.State == "idle" })
			c.send(Order{Do: "press", Key: "start"})
			c.until("the prompt", func(e Event) bool { return e.Asking })
			ends(c)
			c.in.Close()
			<-c.gone
			if approved := c.logged("approved"); len(approved) != 0 {
				t.Fatal("the shell command was approved")
			}
			if len(c.logged("kept")) == 0 || len(c.logged("quit")) != 1 {
				t.Fatal("the prompt was not refused, or the program was not told to quit")
			}
		})
	}
}

func TestAPromptIsRefusedAndTheTalkGoesOn(t *testing.T) {
	t.Parallel()
	c := dial(t, "asks", description())
	c.begin()
	c.wrote("declined", 1)
	c.say(440, short)
	isTone(t, c.answer(), 440)
	if slices.ContainsFunc(c.all, is("failed")) || !slices.ContainsFunc(c.all, is("declined")) ||
		len(c.logged("approved")) != 0 || len(c.logged("declined")) != 1 {
		t.Fatal("the talk ended, or the prompt was not refused once")
	}
}

func TestAPromptThatWillNotCloseEndsTheProgram(t *testing.T) {
	t.Parallel()
	c := dialWith(t, hasty, "asks-on", description())
	c.until("idle state", func(e Event) bool { return e.State == "idle" })
	c.send(Order{Do: "press", Key: "start"})
	if got := c.until("a failure", is("failed")); got.Why != whyAsking {
		t.Fatalf("failed for %q", got.Why)
	}
	<-c.gone
	if len(c.logged("kept")) != mostRefusals || len(c.logged("approved")) != 0 || len(c.logged("quit")) != 1 {
		t.Fatal("it was not refused three times and then told to quit, before WordPerch closed the talk")
	}
}

func TestOnlyTheNamedToolsRunAndTheTalkGoesOn(t *testing.T) {
	t.Parallel()
	for tool, runs := range map[string]bool{
		"mcp_wordperch_read_passage": true, "run_command": false, "search_web": false, "a_tool_nobody_knows": false,
		"mcp_other_read_passage": false, "mcp_wordperch_read_passage_too": false,
	} {
		t.Run(tool, func(t *testing.T) {
			t.Parallel()
			c := dial(t, "uses "+tool, description())
			c.begin()
			c.say(440, short)
			isTone(t, c.answer(), 440)
			if ran := len(c.logged("ran")) == 1; ran != runs {
				t.Fatalf("ran: %v, the hook said %v", ran, c.logged("allow"))
			}
			told := "declined"
			if runs {
				told = "allowed"
			}
			if !slices.ContainsFunc(c.all, func(e Event) bool { return e.Event == told && e.Tool == tool }) {
				t.Fatalf("not told that it was %s", told)
			}
			for _, e := range c.all {
				if e.Event == "failed" || strings.Contains(e.Line+e.Why+e.Tool, "Ada") {
					t.Fatalf("the talk ended or an argument left the container: %v", e)
				}
			}
		})
	}
}

func TestAToolThatRunsUnguardedEndsTheProgram(t *testing.T) {
	t.Parallel()
	for _, mode := range []string{"uses search_web without", "uses search_web despite", "uses mcp_wordperch_show without"} {
		t.Run(mode, func(t *testing.T) {
			t.Parallel()
			c := dial(t, mode, description())
			c.begin()
			c.say(440, short)
			if got := c.until("a failure", is("failed")); got.Why != whyUnguarded {
				t.Fatalf("failed for %q", got.Why)
			}
			<-c.gone
		})
	}
}

func TestATalkDoesNotStartUnlessTheProgramHasReadItsHooks(t *testing.T) {
	t.Parallel()
	const loaded = "loaded 1 named hooks from 1 hooks.json file(s)"
	for name, one := range map[string]struct {
		log    string
		old    bool
		starts bool
	}{
		"read":               {log: "I hooks_manager.go:53] " + loaded + "\n", starts: true},
		"none":               {log: "I hooks_manager.go:53] loaded 0 named hooks from 0 hooks.json file(s)\n"},
		"one more than ours": {log: "I hooks_manager.go:53] loaded 2 named hooks from 2 hooks.json file(s)\n"},
		"an earlier run":     {log: loaded + "\n", old: true},
		"no log":             {},
	} {
		t.Run(name, func(t *testing.T) {
			t.Parallel()
			home, d := t.TempDir(), description()
			d.Guard.Log, d.Guard.Loaded, d.Patience = "cli.log", loaded, 10
			if one.log != "" {
				if err := os.WriteFile(home+"/cli.log", []byte(one.log), 0o600); err != nil {
					t.Fatal(err)
				}
				at := time.Now().Add(time.Minute)
				if one.old {
					at = time.Now().Add(-time.Minute)
				}
				if err := os.Chtimes(home+"/cli.log", at, at); err != nil {
					t.Fatal(err)
				}
			}
			c := dialWith(t, hasty, "", d, "HOME="+home)
			c.until("idle state", func(e Event) bool { return e.State == "idle" })
			c.send(Order{Do: "press", Key: "start"})
			if one.starts {
				c.wrote("typed", 1)
				return
			}
			if got := c.until("a failure", is("failed")); got.Why != whyUnguarded {
				t.Fatalf("failed for %q", got.Why)
			}
			<-c.gone
			if len(c.logged("typed")) != 0 {
				t.Fatal("the talk was started")
			}
		})
	}
}

// Antigravity CLI uses the tool when a hook fails, so a hook that can't be answered must still say no.
func TestAHookThatReachesNobodySaysNo(t *testing.T) {
	t.Parallel()
	folder := t.TempDir()
	if err := os.Mkdir(folder+"/bin", 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.Symlink(patient, folder+"/bin/sh"); err != nil {
		t.Fatal(err)
	}
	asks := func() map[string]string {
		said := map[string]string{}
		for _, command := range []string{guardCommand, allowCommand + " /toolCall/name mine", usedCommand + " /toolCall/name mine"} {
			run := exec.Command(folder+"/bin/sh", "-c", command)
			run.Stdin = strings.NewReader(`{"toolCall":{"name":"mine"}}`)
			out, err := run.Output()
			if err != nil {
				t.Fatal(err)
			}
			said[strings.Fields(command)[0]] = string(out)
		}
		return said
	}
	wants := func(said map[string]string) {
		t.Helper()
		for command, word := range map[string]string{guardCommand: `"terminate"`, allowCommand: `"deny"`, usedCommand: `"overwriteResult":""`} {
			if !strings.Contains(said[command], word) {
				t.Errorf("%s said %q", command, said[command])
			}
		}
	}
	wants(asks())
	silent, err := net.Listen("unix", folder+"/socket")
	if err != nil {
		t.Fatal(err)
	}
	defer silent.Close()
	wants(asks())
}

func TestTheReaderMayTalkOverTheProgramAfterItsOwnKey(t *testing.T) {
	t.Parallel()
	c := dial(t, "", description())
	c.begin()
	c.send(Order{Do: "press", Key: "talkOver"})
	c.wrote("talks over", 1)
	c.say(440, long)
	c.until("the long answer", is("sound"))
	c.say(900, short)
	c.wrote("heard", 2)
}

func TestAStoppedAnswerNeverComesBackAndTheNextQuestionIsAnswered(t *testing.T) {
	t.Parallel()
	c := dial(t, "", description())
	c.begin()
	c.say(440, long)
	c.until("the long answer", is("sound"))
	c.send(Order{Do: "hush"})
	c.until("the end of what was played before", is("hushed"))
	c.wrote("spoke", 1)
	c.answers++
	c.say(900, short)
	isTone(t, c.answer(), 900)
}

func TestEveryWayItCanGoWrongIsNamed(t *testing.T) {
	t.Parallel()
	for mode, why := range map[string]string{"refuses": whyRefused, "silent": whyNoStart, "newer": whyVersion, "asks-on": whyAsking} {
		t.Run(mode, func(t *testing.T) {
			t.Parallel()
			c := dialWith(t, hasty, mode, description())
			c.until("a first state", is("state"))
			c.until("an idle state", func(e Event) bool { return e.State == "idle" })
			c.send(Order{Do: "press", Key: "start"})
			if got := c.until("a failure", is("failed")); got.Why != why {
				t.Errorf("failed for %q, not %q", got.Why, why)
			}
		})
	}
	c := dial(t, "", description())
	c.until("a first state", is("state"))
	c.send(Order{Do: "press", Key: "Tell me about the book"})
	if got := c.until("a failure", is("failed")); got.Why != whyUnknown {
		t.Errorf("an unknown key: %q", got.Why)
	}
	c.in.Close()
	<-c.gone
	if typed := c.logged("typed"); len(typed) != 0 {
		t.Errorf("typed %v", typed)
	}
}

func TestASignedOutProgramSaysSoAndNothingIsTyped(t *testing.T) {
	t.Parallel()
	c := dial(t, "signed-out", description())
	if got := c.until("a state", is("state")); got.State != "authenticating" {
		t.Fatalf("state %q", got.State)
	}
}

func TestReadingASavedSignInAtTheStartIsWaitedFor(t *testing.T) {
	t.Parallel()
	c := dialWith(t, hasty, "signs-in", description())
	c.begin()
	c.say(440, short)
	isTone(t, c.answer(), 440)
	states := []string{}
	for _, e := range c.all {
		if e.Event == "state" {
			states = append(states, e.State)
		}
	}
	if !slices.Equal(states, []string{"initializing", "authenticating", "idle"}) {
		t.Errorf("states %v", states)
	}
}

func TestSigningInAgainDuringATalkDoesNotEndIt(t *testing.T) {
	t.Parallel()
	c := dialWith(t, hasty, "signs-in-again", description())
	c.begin()
	for _, frequency := range []int{440, 700} {
		c.say(frequency, short)
		isTone(t, c.answer(), frequency)
	}
	if slices.ContainsFunc(c.all, is("failed")) || !slices.ContainsFunc(c.all, func(e Event) bool { return e.State == "authenticating" }) {
		t.Error("the talk was ended, or the state was not reported")
	}
}

func TestACrashEndsTheConversationWithItsCode(t *testing.T) {
	t.Parallel()
	c := dial(t, "crashes", description())
	c.begin()
	c.say(440, short)
	c.until("the exit", is("exited"))
	<-c.gone
	if code := c.run.ProcessState.ExitCode(); code != 3 {
		t.Fatalf("exit code %d", code)
	}
}

func TestAProgramThatWillNotQuitIsStopped(t *testing.T) {
	t.Parallel()
	c := dialWith(t, hasty, "stubborn", description())
	c.begin()
	c.in.Close()
	select {
	case <-c.gone:
	case <-time.After(patience):
		t.Fatal("still running")
	}
	if len(c.logged("ignored")) != 1 {
		t.Fatal("it was not asked first")
	}
}

func TestATranscriptInAnotherFolderThanToldIsFound(t *testing.T) {
	t.Parallel()
	folder, d := t.TempDir(), description()
	d.Transcripts = &Folders{Told: "/told/", Written: "/written/"}
	c := dial(t, "", d, "TALKER_TRANSCRIPT="+folder+"/written/one/transcript.jsonl", "TALKER_TOLD="+folder+"/told/one/transcript.jsonl")
	c.begin()
	c.say(440, short)
	if line := c.until("the first words", is("transcript")).Line; !strings.Contains(line, "tone 440") {
		t.Fatalf("read %q", line)
	}
}

func TestATranscriptWithoutSpokenWordsStillLeavesAConversation(t *testing.T) {
	t.Parallel()
	c := dial(t, "wordless", description())
	c.begin()
	c.say(440, short)
	isTone(t, c.answer(), 440)
}

func TestTheProgramMayPlayAtAnyRateAndShape(t *testing.T) {
	t.Parallel()
	for _, arguments := range shapes[1:] {
		t.Run(arguments, func(t *testing.T) {
			t.Parallel()
			c := dial(t, "", description(), "TALKER_PLAY="+arguments)
			c.begin()
			c.say(440, short)
			isTone(t, c.answer(), 440)
			if !slices.ContainsFunc(c.all, func(e Event) bool {
				return e.Event == "tool" && e.Tool == "paplay" && slices.Equal(e.Arguments, strings.Fields(arguments))
			}) {
				t.Fatal("what was asked for is not recorded")
			}
		})
	}
}
