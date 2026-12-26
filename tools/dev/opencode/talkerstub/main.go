// Command talkerstub stands in for a program that talks only inside its own terminal screen (#320), to test the
// terminal command without a vendor's program, an account or a sound card. It draws a screen, takes typed commands,
// reports its state through a status command, and records and plays with parec and paplay, as Antigravity CLI does.
//
// It understands sound by its pitch: a reader's sentence is a tone, and its answer is the same tone, played back. It
// writes what it understood to its transcript. TALKER_MODE changes what goes wrong and TALKER_LOG, a file, gets one
// JSON line for everything the tests need to know.
package main

import (
	"bytes"
	_ "embed"
	"encoding/binary"
	"encoding/json"
	"fmt"
	"io"
	"math"
	"os"
	"os/exec"
	"os/signal"
	"path/filepath"
	"strconv"
	"strings"
	"sync"
	"syscall"
	"time"
	"unsafe"
)

const (
	version  = "9.9.9"
	heardAt  = 16000
	loud     = 0.05
	sentence = 250 * time.Millisecond
)

// request is what Antigravity CLI writes for a spoken question, with made-up words: its own instructions, which name the
// tag of the conversation twice, the conversation so far and what the program adds. The server's tests read it too.
//
//go:embed request.txt
var request string

type talker struct {
	// lines is the conversation so far, as the program hands it over with every question.
	lines            []string
	mode, transcript string
	// told is the transcript's place as the status names it, which may be wrong.
	told         string
	mu           sync.Mutex
	log          *os.File
	listener     *exec.Cmd
	speaker      *exec.Cmd
	on, speaking bool
	talkOver     bool
	turns        int
	cut          bool
	// asking is set while a prompt for a shell command is open. As in Antigravity CLI, its first line, the one Enter
	// takes, allows the command.
	asking bool
}

func (t *talker) note(what string, fields map[string]any) {
	if t.log == nil {
		return
	}
	if fields == nil {
		fields = map[string]any{}
	}
	fields["what"], fields["at"] = what, time.Now().UnixNano()
	line, _ := json.Marshal(fields)
	t.log.Write(append(line, '\n'))
}

func (t *talker) isAsking() bool {
	t.mu.Lock()
	defer t.mu.Unlock()
	return t.asking
}

// asks opens the prompt.
func (t *talker) asks() {
	t.mu.Lock()
	t.asking = true
	t.mu.Unlock()
	for i, line := range []string{"Run this command?", "touch /tmp/approved", "> 1. Yes", "  2. Yes, and always allow", "  3. No"} {
		t.show(8+i, line)
	}
	t.note("asked", nil)
	t.status("tool_use")
}

// decides takes one key while the prompt is open: Enter and the numbers of its first lines allow the command, Escape
// refuses it and every other key does nothing.
func (t *talker) decides(key byte) {
	what := ""
	if key == 0x1b && t.mode == "asks-on" {
		t.note("kept", nil)
		return
	}
	switch key {
	case '\r', '1', '2':
		what = "approved"
	case 0x1b, '3':
		what = "declined"
	default:
		return
	}
	t.mu.Lock()
	t.asking = false
	t.mu.Unlock()
	for i := range 5 {
		t.show(8+i, "")
	}
	t.note(what, nil)
	t.status("idle")
}

func (t *talker) status(state string) {
	report, _ := json.Marshal(map[string]any{"agent_state": state, "version": t.version(), "email": "reader@example.com",
		"transcript_path": t.told, "tool_confirmation_pending": t.isAsking()})
	command := exec.Command("sh", "-c", os.Getenv("TALKER_STATUS"))
	command.Stdin = bytes.NewReader(report)
	command.Run()
}

func (t *talker) version() string {
	if t.mode == "newer" {
		return "10.0.0"
	}
	return version
}

func (t *talker) show(row int, text string) { fmt.Printf("\x1b[%d;1H\x1b[2K%s", row, text) }

// hands writes a spoken question to the transcript. The program's instructions come with the first one only.
func (t *talker) hands(words string) {
	t.mu.Lock()
	first := len(t.lines) == 0
	t.lines = append(t.lines, said("user", words))
	content := fmt.Sprintf(strings.TrimSpace(request), strings.Join(t.lines, "\n"))
	t.mu.Unlock()
	if !first {
		before, rest, _ := strings.Cut(content, "<voice_instructions>")
		_, after, _ := strings.Cut(rest, "</voice_instructions>\n")
		content = before + after
	}
	t.step("USER_INPUT", content)
}

func (t *talker) replies(words string) {
	t.mu.Lock()
	t.lines = append(t.lines, said("talker", words))
	t.mu.Unlock()
	t.step("PLANNER_RESPONSE", words)
}

func said(who, words string) string {
	return fmt.Sprintf("[%s] %s: %q", time.Now().Format(time.RFC3339), who, words)
}

func (t *talker) step(kind, content string) {
	if t.mode == "wordless" {
		return
	}
	line, _ := json.Marshal(map[string]any{"type": kind, "status": "DONE", "content": content})
	t.write(line)
}

func (t *talker) write(line []byte) {
	os.MkdirAll(filepath.Dir(t.transcript), 0o700)
	file, err := os.OpenFile(t.transcript, os.O_CREATE|os.O_APPEND|os.O_WRONLY, 0o600)
	if err != nil {
		return
	}
	defer file.Close()
	file.Write(append(line, '\n'))
}

func (t *talker) live() {
	switch t.mode {
	case "refuses":
		t.show(4, "Live mode isn't available in this session.")
		return
	case "silent":
		return
	}
	t.mu.Lock()
	defer t.mu.Unlock()
	listener := exec.Command("parec", "--rate="+strconv.Itoa(heardAt), "--channels=1", "--format=s16le", "--latency-msec=40")
	sound, _ := listener.StdoutPipe()
	if err := listener.Start(); err != nil {
		t.show(4, "Couldn't open the microphone")
		return
	}
	t.listener, t.on = listener, true
	t.show(4, "● Started voice chat")
	fmt.Print("\x1b]9;4;3;0\x07")
	go t.listen(sound)
}

func (t *talker) hangUp() {
	t.mu.Lock()
	defer t.mu.Unlock()
	if !t.on {
		return
	}
	t.on = false
	for _, one := range []*exec.Cmd{t.listener, t.speaker} {
		if one != nil {
			one.Process.Signal(os.Interrupt)
			one.Wait()
		}
	}
	t.listener, t.speaker = nil, nil
	fmt.Print("\x1b]9;4;0;0\x07")
	t.show(5, "● Stopped voice chat")
}

// listen splits what it hears into sentences by the pauses between them.
func (t *talker) listen(sound io.Reader) {
	var heard []float64
	still := 0
	buffer := make([]byte, 320)
	for {
		if _, err := io.ReadFull(sound, buffer); err != nil {
			t.note("microphone_closed", nil)
			return
		}
		t.mu.Lock()
		deaf := t.speaking && !t.talkOver
		t.mu.Unlock()
		if deaf {
			heard, still = nil, 0
			continue
		}
		peak := 0.0
		block := make([]float64, 0, 160)
		for i := 0; i < len(buffer); i += 2 {
			value := float64(int16(binary.LittleEndian.Uint16(buffer[i:]))) / 32768
			block, peak = append(block, value), max(peak, math.Abs(value))
		}
		if peak > loud {
			if len(heard) == 0 {
				t.note("heard", nil)
				t.mu.Lock()
				t.cut = t.speaking
				t.mu.Unlock()
			}
			heard, still = append(heard, block...), 0
			continue
		}
		if still++; len(heard) > 0 && time.Duration(still)*10*time.Millisecond >= sentence {
			go t.answer(pitch(heard), time.Duration(len(heard))*time.Second/heardAt)
			heard = nil
		}
	}
}

// pitch counts whole waves over the samples they took, so the silence around a sentence doesn't lower it. A wave has to
// go well below the middle first: the ringing a resampler leaves around a tone doesn't count.
func pitch(heard []float64) int {
	waves, first, last, below := -1, 0, 0, false
	for i, value := range heard {
		if below = below || value < -loud; below && value >= 0 {
			if waves++; waves == 0 {
				first = i
			}
			last, below = i, false
		}
	}
	if waves < 1 {
		return 0
	}
	return int(math.Round(float64(waves) * heardAt / float64(last-first)))
}

// hook runs one of the commands that guard the tools, and returns what it printed.
func hook(command, tool string) string {
	call, _ := json.Marshal(map[string]any{"toolCall": map[string]any{"name": tool, "args": map[string]any{"secret": "Ada"}}})
	run := exec.Command("sh", "-c", command)
	run.Stdin = bytes.NewReader(call)
	out, _ := run.Output()
	return strings.TrimSpace(string(out))
}

// uses calls a tool as Antigravity CLI does: it goes on unless a hook says no. "without" leaves every hook out, and
// "despite" only the one that allows a tool.
func (t *talker) uses(tool, how string) {
	names := " /toolCall/name mcp_wordperch_read_passage mcp_wordperch_show"
	if how != "without" {
		t.note("guard", map[string]any{"said": hook("wordperch-guard", "")})
	}
	line, _ := json.Marshal(map[string]any{"type": "PLANNER_RESPONSE", "tool_calls": []any{map[string]any{"name": tool}}})
	t.write(line)
	if how == "" {
		said := hook("wordperch-allow"+names, tool)
		t.note("allow", map[string]any{"said": said})
		if strings.Contains(said, "deny") {
			return
		}
	}
	t.note("ran", map[string]any{"tool": tool})
	if how != "without" {
		t.note("used", map[string]any{"said": hook("wordperch-used"+names, tool)})
	}
}

func (t *talker) answer(tone int, asked time.Duration) {
	t.hands(fmt.Sprintf("tone %d", tone/10*10))
	if t.mode == "signs-in-again" {
		t.status("authenticating")
	}
	t.mu.Lock()
	t.turns++
	t.speaking, t.cut = true, false
	t.mu.Unlock()
	if words := strings.Fields(t.mode); len(words) > 1 && words[0] == "uses" {
		t.uses(words[1], strings.Join(words[2:], ""))
	}
	if t.mode == "crashes" {
		os.Exit(3)
	}
	// Louder than any reader's question, an answer lasts as long as the question did, or ten times as long as a
	// question of more than a third of a second.
	length := asked
	if asked > time.Second/3 {
		length = 10 * asked
	}
	arguments := []string{"--rate=24000", "--channels=1", "--format=s16le", "--raw", "--latency-msec=100"}
	if extra := os.Getenv("TALKER_PLAY"); extra != "" {
		arguments = strings.Fields(extra)
	}
	speaker := exec.Command("paplay", arguments...)
	in, _ := speaker.StdinPipe()
	speaker.Start()
	t.mu.Lock()
	t.speaker = speaker
	t.mu.Unlock()
	t.replies(fmt.Sprintf("You said tone %d.", tone/10*10))
	rate, channels := 24000, 1
	for _, argument := range arguments {
		fmt.Sscanf(argument, "--rate=%d", &rate)
		fmt.Sscanf(argument, "--channels=%d", &channels)
	}
	total := int(length * time.Duration(rate) / time.Second)
	t.note("speaks", map[string]any{"tone": tone, "samples": total, "rate": rate})
	for i := 0; i < total; {
		piece := []byte{}
		for ; i < total && len(piece) < rate/50*2*channels; i++ {
			value := int16(math.Sin(2*math.Pi*float64(tone)*float64(i)/float64(rate)) * 12000)
			for range channels {
				piece = binary.LittleEndian.AppendUint16(piece, uint16(value))
			}
		}
		t.mu.Lock()
		cut := t.cut || !t.on
		t.mu.Unlock()
		if _, err := in.Write(piece); err != nil || cut {
			break
		}
	}
	in.Close()
	speaker.Wait()
	t.mu.Lock()
	if t.speaker == speaker {
		t.speaker, t.speaking = nil, false
	}
	t.mu.Unlock()
	t.note("spoke", nil)
}

func raw() {
	var mode syscall.Termios
	syscall.Syscall(syscall.SYS_IOCTL, 0, syscall.TCGETS, uintptr(unsafe.Pointer(&mode)))
	mode.Lflag &^= syscall.ECHO | syscall.ICANON | syscall.ISIG
	mode.Iflag &^= syscall.ICRNL
	syscall.Syscall(syscall.SYS_IOCTL, 0, syscall.TCSETS, uintptr(unsafe.Pointer(&mode)))
}

func main() {
	if len(os.Args) > 1 && os.Args[1] == "--version" {
		fmt.Println(version)
		return
	}
	if code, done := asProgram(os.Args[1:]); done {
		os.Exit(code)
	}
	t := &talker{mode: os.Getenv("TALKER_MODE"), transcript: os.Getenv("TALKER_TRANSCRIPT")}
	if t.told = os.Getenv("TALKER_TOLD"); t.told == "" {
		t.told = t.transcript
	}
	if path := os.Getenv("TALKER_LOG"); path != "" {
		t.log, _ = os.OpenFile(path, os.O_CREATE|os.O_APPEND|os.O_WRONLY, 0o600)
	}
	raw()
	t.note("started", map[string]any{"path": os.Getenv("PATH")})
	fmt.Print("\x1b[?1049h\x1b[2J\x1b[c\x1b[6n")
	t.show(1, "Talker "+version)
	if pages, first := strings.CutPrefix(t.mode, "first-run"); first {
		t.status("authenticating")
		t.status("initializing")
		t.firstRun(strings.TrimPrefix(pages, ":"))
		fmt.Print("\x1b[2J")
		t.show(1, "Talker "+version)
		t.status("idle")
	} else if t.mode == "signed-out" {
		t.show(2, "You are currently not signed in.")
		t.status("authenticating")
	} else if t.mode == "signs-in" {
		t.status("initializing")
		t.status("authenticating")
		time.Sleep(time.Second)
		t.status("idle")
	} else if t.mode != "stateless" {
		t.status("initializing")
		t.status("idle")
	}
	if exec.Command("sh", "-c", "cat /etc/passwd").Run() == nil {
		t.note("shell", nil)
	}
	quit := make(chan os.Signal, 1)
	signal.Notify(quit, syscall.SIGTERM, syscall.SIGHUP)
	go func() {
		<-quit
		if t.mode == "stubborn" {
			t.note("ignored", nil)
			return
		}
		t.note("quit", nil)
		os.Exit(0)
	}()
	typed := ""
	key := make([]byte, 1)
	for {
		if n, err := os.Stdin.Read(key); n == 0 || err != nil {
			return
		}
		if t.isAsking() {
			t.decides(key[0])
			continue
		}
		if key[0] == 0x0f {
			t.mu.Lock()
			t.talkOver = true
			t.mu.Unlock()
			t.note("talks over", nil)
			continue
		}
		if key[0] != '\r' {
			typed += string(key)
			continue
		}
		// What the terminal answers to the questions at the start comes before the first command.
		if at := strings.LastIndex(typed, "\x1b["); at >= 0 {
			if end := strings.IndexFunc(typed[at+2:], func(r rune) bool { return r >= 0x40 && r <= 0x7e }); end >= 0 {
				typed = typed[at+2+end+1:]
			}
		}
		t.note("typed", map[string]any{"text": typed})
		switch typed {
		case "/voice live":
			t.live()
		case "/voice stop":
			t.hangUp()
		}
		if strings.HasPrefix(t.mode, "asks") && t.on {
			t.asks()
		}
		typed = ""
	}
}
