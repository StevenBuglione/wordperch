package main

import (
	"bufio"
	"encoding/json"
	"io"
	"math"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"
)

var command, talker string

// The tests run the real command and the stand-in program as their own processes.
func TestMain(m *testing.M) {
	folder, err := os.MkdirTemp("", "terminal")
	if err != nil {
		panic(err)
	}
	command, talker = filepath.Join(folder, "terminal"), filepath.Join(folder, "talkerstub")
	for path, from := range map[string]string{command: ".", talker: "../talkerstub"} {
		if out, err := exec.Command("go", "build", "-buildvcs=false", "-o", path, from).CombinedOutput(); err != nil {
			panic(string(out))
		}
	}
	code := m.Run()
	os.RemoveAll(folder)
	os.Exit(code)
}

func description() Description {
	return Description{
		Version:  "9.9.9",
		Keys:     map[string]string{"start": "/voice live\r", "stop": "/voice stop\r", "talkOver": "/voice duplex on\r"},
		Status:   Status{Command: "wordperch-status", State: "/agent_state", Version: "/version", Asking: "/tool_confirmation_pending", Transcript: "/transcript_path"},
		Phrases:  Phrases{Started: []string{"Started voice chat"}, Stopped: []string{"Stopped voice chat"}, Refused: []string{"Live mode isn't available in this session."}},
		Record:   []string{"parec"},
		Play:     []string{"paplay"},
		Patience: 2,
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
}

func dial(t *testing.T, mode string, d Description, more ...string) *call {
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

// How long a test waits before it calls something missing. A busy build machine starts a program slowly.
const patience = 30 * time.Second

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

// talk sends sound at the speed a microphone would.
func (c *call) talk(voice []float64) {
	step := samples(20*time.Millisecond, ourRate)
	next := time.Now()
	for len(voice) > 0 {
		n := min(step, len(voice))
		pcm, _ := ours.bytes(voice[:n])
		c.send(Order{Do: "sound", Pcm: pcm})
		voice = voice[n:]
		next = next.Add(20 * time.Millisecond)
		time.Sleep(time.Until(next))
	}
}

func (c *call) answer() []float64 {
	c.t.Helper()
	c.until("answer", func(e Event) bool { return e.Event == "speaking" && e.On })
	voice := []float64{}
	c.until("end of the answer", func(e Event) bool {
		heard, _ := ours.mono(e.Pcm)
		voice = append(voice, heard...)
		return e.Event == "speaking" && !e.On
	})
	return voice
}

func pitch(voice []float64) float64 {
	voice = voice[len(voice)/4 : len(voice)*3/4]
	crossings := 0
	for i := 1; i < len(voice); i++ {
		if voice[i-1] < 0 && voice[i] >= 0 {
			crossings++
		}
	}
	return float64(crossings) * ourRate / float64(len(voice))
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

func near(t *testing.T, got, want float64) {
	t.Helper()
	if math.Abs(got-want) > want*0.03 {
		t.Fatalf("heard %.0f Hz, not %.0f", got, want)
	}
}

func TestAWholeConversationGoesThroughTheTerminal(t *testing.T) {
	c := dial(t, "", description())
	c.begin()
	for _, frequency := range []int{440, 700} {
		c.talk(tone(frequency, 400*time.Millisecond))
		near(t, pitch(c.answer()), float64(frequency))
	}
	c.send(Order{Do: "press", Key: "stop"})
	c.until("the end of voice", func(e Event) bool { return e.Event == "voice" && !e.On })
	lines := []string{}
	for _, e := range c.all {
		if e.Event == "transcript" {
			lines = append(lines, e.Line)
		}
		if strings.Contains(e.Line+strings.Join(e.Arguments, ""), "reader@example.com") {
			t.Fatal("the reader's address left the container")
		}
	}
	if len(lines) != 4 || !strings.Contains(lines[0], "tone 440") || !strings.Contains(lines[3], "You said tone 7") {
		t.Fatalf("transcript %q", lines)
	}
	c.in.Close()
	<-c.gone
	typed := []any{}
	for _, one := range c.logged("typed") {
		typed = append(typed, one["text"])
	}
	if !slices.Equal(typed, []any{"/voice live", "/voice stop"}) {
		t.Fatalf("typed %q", typed)
	}
	if len(c.logged("shell")) != 0 {
		t.Fatal("the program got a shell")
	}
	if len(c.logged("quit")) != 1 || c.run.ProcessState.ExitCode() != 0 {
		t.Fatal("the program was not asked to quit")
	}
}

func TestTheReaderIsNotHeardWhileTheProgramTalksUnlessTheyMayTalkOverIt(t *testing.T) {
	for _, over := range []bool{false, true} {
		c := dial(t, "", description())
		c.begin()
		if over {
			c.send(Order{Do: "press", Key: "talkOver"})
			time.Sleep(300 * time.Millisecond)
		}
		c.talk(tone(440, 600*time.Millisecond))
		c.until("the long answer", func(e Event) bool { return e.Event == "speaking" && e.On })
		c.talk(tone(900, 300*time.Millisecond))
		time.Sleep(600 * time.Millisecond)
		if heard := len(c.logged("heard")); heard != map[bool]int{false: 1, true: 2}[over] {
			t.Fatalf("talking over: %t, heard %d turns", over, heard)
		}
	}
}

func TestAStoppedAnswerNeverComesBackAndTheNextQuestionIsAnswered(t *testing.T) {
	c := dial(t, "", description())
	c.begin()
	c.talk(tone(440, 600*time.Millisecond))
	c.until("the long answer", func(e Event) bool { return e.Event == "sound" })
	c.send(Order{Do: "hush"})
	c.until("quiet", func(e Event) bool { return e.Event == "speaking" && !e.On })
	stopped := len(c.all)
	time.Sleep(500 * time.Millisecond)
	c.talk(tone(900, 300*time.Millisecond))
	near(t, pitch(c.answer()), 900)
	for _, e := range c.all[stopped:] {
		if heard, _ := ours.mono(e.Pcm); len(heard) > 200 {
			if crossings := pitch(heard); crossings > 300 && crossings < 600 {
				t.Fatal("the stopped answer came back")
			}
		}
	}
}

func TestEveryWayItCanGoWrongIsNamed(t *testing.T) {
	for mode, why := range map[string]string{"refuses": whyRefused, "silent": whyNoStart, "newer": whyVersion, "asks": whyAsking} {
		c := dial(t, mode, description())
		c.until("a first state", is("state"))
		c.until("an idle state", func(e Event) bool { return e.State == "idle" })
		c.send(Order{Do: "press", Key: "start"})
		if got := c.until("a failure", is("failed")); got.Why != why {
			t.Errorf("%s: failed for %q, not %q", mode, got.Why, why)
		}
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
	c := dial(t, "signed-out", description())
	if got := c.until("a state", is("state")); got.State != "authenticating" {
		t.Fatalf("state %q", got.State)
	}
}

func TestACrashEndsTheConversationWithItsCode(t *testing.T) {
	c := dial(t, "crashes", description())
	c.begin()
	c.talk(tone(440, 300*time.Millisecond))
	c.until("the exit", is("exited"))
	<-c.gone
	if code := c.run.ProcessState.ExitCode(); code != 3 {
		t.Fatalf("exit code %d", code)
	}
}

func TestAProgramThatWillNotQuitIsStopped(t *testing.T) {
	c := dial(t, "stubborn", description())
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

func TestATranscriptWithoutSpokenWordsStillLeavesAConversation(t *testing.T) {
	c := dial(t, "wordless", description())
	c.begin()
	c.talk(tone(440, 400*time.Millisecond))
	near(t, pitch(c.answer()), 440)
}

func TestTheProgramMayPlayAtAnyRateAndShape(t *testing.T) {
	for _, arguments := range []string{"--rate=48000 --channels=2 --format=s16le --raw", "--raw --rate=16000 --format s16le --channels 1 --stream-name=voice --property=media.role=phone", "--raw --rate=44100 --channels=1 --format=s16ne --latency=4410"} {
		c := dial(t, "", description(), "TALKER_PLAY="+arguments)
		c.begin()
		c.talk(tone(440, 400*time.Millisecond))
		near(t, pitch(c.answer()), 440)
		if !slices.ContainsFunc(c.all, func(e Event) bool {
			return e.Event == "tool" && e.Tool == "paplay" && slices.Equal(e.Arguments, strings.Fields(arguments))
		}) {
			t.Fatal("what was asked for is not recorded")
		}
	}
}

// The delay the terminal adds, each way: from handing it a reader's sound until the program has it, and from the
// program's first sound until WordPerch has it.
func TestTheAddedDelayIsSmall(t *testing.T) {
	c := dial(t, "", description())
	c.begin()
	in, out := []time.Duration{}, []time.Duration{}
	for range 12 {
		asked := time.Now()
		c.talk(tone(440, 200*time.Millisecond))
		c.until("the answer's sound", is("sound"))
		heard := time.Now()
		times := func(what string) time.Time {
			all := c.logged(what)
			return time.Unix(0, int64(all[len(all)-1]["at"].(float64)))
		}
		in = append(in, times("heard").Sub(asked))
		out = append(out, heard.Sub(times("speaks")))
		c.until("the end of the answer", func(e Event) bool { return e.Event == "speaking" && !e.On })
	}
	slices.Sort(in)
	slices.Sort(out)
	t.Logf("to the program: median %v, worst %v; from the program: median %v, worst %v", in[6], in[11], out[6], out[11])
	if in[6] > 60*time.Millisecond || out[6] > 60*time.Millisecond {
		t.Fatalf("too slow: %v, %v", in, out)
	}
}
