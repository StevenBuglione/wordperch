package main

import (
	"bufio"
	"encoding/json"
	"errors"
	"io"
	"net"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"sync"
	"syscall"
	"time"
)

const (
	mostLine       = 1 << 20
	mostTranscript = 64 << 10
	// How often the transcript is looked at for new lines.
	glance = 50 * time.Millisecond
	// How long the program has to end by itself after being told to quit.
	farewell = 2 * time.Second
	// How long the terminal waits between a typed command and Enter, so that it doesn't look like pasted text.
	keystroke = 120 * time.Millisecond
)

// Event is one line to WordPerch.
type Event struct {
	Event     string   `json:"event"`
	State     string   `json:"state,omitempty"`
	Version   string   `json:"version,omitempty"`
	Asking    bool     `json:"asking,omitempty"`
	On        bool     `json:"on"`
	Pcm       []byte   `json:"pcm,omitempty"`
	Line      string   `json:"line,omitempty"`
	Tool      string   `json:"tool,omitempty"`
	Arguments []string `json:"arguments,omitempty"`
	Rate      int      `json:"rate,omitempty"`
	Why       string   `json:"why,omitempty"`
}

// Order is one line from WordPerch.
type Order struct {
	Do  string `json:"do"`
	Key string `json:"key"`
	Pcm []byte `json:"pcm"`
}

// The reasons a conversation can't go on. The plugin turns them into words.
const (
	whyVersion    = "another_version"
	whyNoStatus   = "no_status"
	whyNoStart    = "not_started"
	whyNoListener = "not_listening"
	whyRefused    = "refused"
	whyAsking     = "asks_permission"
	whyUnguarded  = "not_guarded"
	whyUnknown    = "unknown_order"
	whyPage       = "unknown_page"
	whyChanged    = "changed_page"
	whyQuestion   = "unanswered_question"
)

// The states of a terminal's progress bar that a program sets with OSC 9;4.
const (
	busyBar = 3
	waitBar = 4
)

const (
	// How long the program may show that it needs an answer before it gets one, which is always no.
	mostAsking = 1500 * time.Millisecond
	// How long the microphone must be down, with nothing else saying that voice is on, before voice counts as over.
	mostSilent = 2 * time.Second
	// How long the program may take to report its first state, in seconds.
	mostStarting = 15
)

type server struct {
	d      Description
	folder string
	device *Device
	screen *Screen
	typing sync.Mutex
	ours   *os.File

	out sync.Mutex
	to  *bufio.Writer

	mu         sync.Mutex
	state      Event
	transcript string
	asked      time.Time
	started    bool
	voice      bool
	stopping   bool
	seen       map[string]bool
	asking     time.Time
	// declining is set while a prompt is being refused, and wanted is the last tool the program wanted to use.
	declining bool
	wanted    string
	// proven is set once the program has run one of the hooks that guard its tools.
	proven  bool
	program int
	busy    bool
	failed  bool
	born    time.Time
	// While a page is being answered, a new state waits, so that WordPerch hears of the answer first.
	turning bool
	held    *Event
}

func (s *server) tell(e Event) {
	line, err := json.Marshal(e)
	if err != nil {
		return
	}
	s.out.Lock()
	defer s.out.Unlock()
	s.to.Write(append(line, '\n'))
	s.to.Flush()
}

func (s *server) fail(why, detail string) {
	s.mu.Lock()
	first := !s.failed && !s.stopping
	s.failed = true
	s.mu.Unlock()
	if first {
		s.tell(Event{Event: "failed", Why: why, Line: detail})
	}
}

// press types one of the manifest's keys. There is no way to type anything else.
func (s *server) press(name string) {
	text, known := s.d.Keys[name]
	if !known {
		s.fail(whyUnknown, name)
		return
	}
	if name == "start" && !s.loaded() {
		s.abandon(whyUnguarded, "")
		return
	}
	s.mu.Lock()
	if s.failed && name != "stop" {
		s.mu.Unlock()
		return
	}
	switch name {
	case "start":
		s.asked = time.Now()
	case "stop":
		s.stopping = true
	case "talkOver":
		s.device.setTalkOver(true)
	}
	s.mu.Unlock()
	s.typing.Lock()
	defer s.typing.Unlock()
	body, enter := strings.CutSuffix(text, "\r")
	if enter && s.prompted() {
		s.fail(whyAsking, "")
		return
	}
	s.ours.WriteString(body)
	if !enter {
		return
	}
	time.Sleep(keystroke)
	if s.prompted() {
		s.fail(whyAsking, "")
		return
	}
	s.ours.WriteString("\r")
}

func (s *server) order(line []byte) {
	var o Order
	if json.Unmarshal(line, &o) != nil {
		s.fail(whyUnknown, "")
		return
	}
	switch o.Do {
	case "press":
		s.press(o.Key)
	case "sound":
		voice, _ := ours.mono(o.Pcm)
		s.device.hear(voice)
	case "hush":
		s.device.hush()
		// Everything WordPerch reads before this line still belongs to the stopped answer.
		s.tell(Event{Event: "hushed"})
	default:
		s.fail(whyUnknown, o.Do)
	}
}

func field(value any, name string) any {
	for _, part := range strings.Split(strings.TrimPrefix(name, "/"), "/") {
		fields, _ := value.(map[string]any)
		value = fields[part]
	}
	return value
}

// status takes the state the program reports about itself. Nothing but the named fields leaves the container: the
// report also holds the reader's email address.
func (s *server) status(report []byte) {
	var value any
	if json.Unmarshal(report, &value) != nil {
		return
	}
	next := Event{Event: "state"}
	next.State, _ = field(value, s.d.Status.State).(string)
	next.Version, _ = field(value, s.d.Status.Version).(string)
	if s.d.Status.Asking != "" {
		next.Asking, _ = field(value, s.d.Status.Asking).(bool)
	}
	path := ""
	if s.d.Status.Transcript != "" {
		path, _ = field(value, s.d.Status.Transcript).(string)
	}
	s.mu.Lock()
	s.transcript = path
	changed := next.State != s.state.State || next.Version != s.state.Version || next.Asking != s.state.Asking
	s.state = next
	if changed && s.turning {
		s.held = &next
		changed = false
	}
	s.mu.Unlock()
	if s.d.Version != "" && next.Version != "" && next.Version != s.d.Version {
		s.fail(whyVersion, next.Version)
	}
	if next.Asking {
		go s.decline()
	}
	if changed && next.State != "" {
		s.tell(next)
	}
}

func (s *server) progress(state int) {
	switch state {
	case busyBar:
		s.voiceIs(true, "progress")
	case waitBar:
		s.mu.Lock()
		if s.started && s.asking.IsZero() {
			s.asking = time.Now()
		}
		s.mu.Unlock()
		return
	}
	s.mu.Lock()
	s.asking, s.busy = time.Time{}, state == busyBar
	s.mu.Unlock()
}

func (s *server) voiceIs(on bool, by string) {
	s.mu.Lock()
	changed := s.voice != on && (on || s.started) && !s.asked.IsZero()
	if changed {
		s.voice = on
		s.started = s.started || on
	}
	s.mu.Unlock()
	if changed {
		s.tell(Event{Event: "voice", On: on, Line: by})
	}
}

// look searches the screen for the manifest's phrases. A phrase counts once, when it first appears after voice was
// asked for.
func (s *server) look() {
	s.mu.Lock()
	waiting := !s.asked.IsZero()
	s.mu.Unlock()
	if !waiting {
		return
	}
	view := s.screen.View()
	text := view.Text()
	find := func(phrases []string) string {
		for _, phrase := range phrases {
			if !s.seen[phrase] && strings.Contains(text, phrase) {
				s.seen[phrase] = true
				return phrase
			}
		}
		return ""
	}
	if phrase := find(s.d.Phrases.Refused); phrase != "" {
		s.fail(whyRefused, phrase)
	}
	if find(s.d.Phrases.Started) != "" {
		s.voiceIs(true, "screen")
	}
	if find(s.d.Phrases.Stopped) != "" {
		s.voiceIs(false, "screen")
	}
}

// watch notices what never happened.
func (s *server) watch() {
	s.device.settle()
	s.mu.Lock()
	now, patience := time.Now(), allowed(seconds(s.d.Patience))
	silent := s.state.State == "" && now.Sub(s.born) > allowed(seconds(mostStarting))
	unstarted := !s.asked.IsZero() && !s.started && now.Sub(s.asked) > patience
	listens, since := s.device.listening()
	unheard := s.voice && !listens && since.IsZero() && now.Sub(s.asked) > patience
	over := s.voice && !listens && !s.busy && !since.IsZero() && now.Sub(since) > mostSilent
	asks := !s.asking.IsZero() && now.Sub(s.asking) > mostAsking
	s.mu.Unlock()
	switch {
	case silent:
		s.fail(whyNoStatus, "")
	case unstarted:
		s.fail(whyNoStart, "")
	case unheard:
		s.fail(whyNoListener, "")
	case asks:
		go s.decline()
	case over:
		s.voiceIs(false, "microphone")
	}
}

// follow passes on each new line of the program's own transcript.
func (s *server) follow(done <-chan struct{}) {
	var path string
	var at int64
	var held []byte
	ticker := time.NewTicker(glance)
	defer ticker.Stop()
	for {
		select {
		case <-done:
			return
		case <-ticker.C:
		}
		s.watch()
		s.mu.Lock()
		current := s.d.written(s.transcript)
		s.mu.Unlock()
		if current != path {
			path, at, held = current, 0, nil
		}
		if path == "" {
			continue
		}
		fresh := after(path, at)
		at += int64(len(fresh))
		held = append(held, fresh...)
		for {
			line, rest, whole := strings.Cut(string(held), "\n")
			if !whole {
				break
			}
			held = []byte(rest)
			if line != "" && len(line) <= mostTranscript {
				s.calls(line)
				s.tell(Event{Event: "transcript", Line: line})
			}
		}
		if len(held) > mostLine {
			held = nil
		}
	}
}

// written is where the transcript really is.
func (d Description) written(path string) string {
	if _, err := os.Lstat(path); err == nil || d.Transcripts == nil || d.Transcripts.Told == "" {
		return path
	}
	elsewhere := strings.Replace(path, d.Transcripts.Told, d.Transcripts.Written, 1)
	if _, err := os.Lstat(elsewhere); err == nil {
		return elsewhere
	}
	return path
}

func after(path string, at int64) []byte {
	info, err := os.Lstat(path)
	if err != nil || !info.Mode().IsRegular() {
		return nil
	}
	file, err := os.Open(path)
	if err != nil {
		return nil
	}
	defer file.Close()
	fresh, _ := io.ReadAll(io.NewSectionReader(file, at, mostLine))
	return fresh
}

// serves answers one tool the program started.
func (s *server) serves(connection net.Conn) {
	in := bufio.NewReaderSize(connection, 1<<16)
	line, err := in.ReadBytes('\n')
	if err != nil {
		connection.Close()
		return
	}
	g, err := greeting(line)
	if err != nil {
		connection.Close()
		return
	}
	reply := func(a Answer) {
		text, _ := json.Marshal(a)
		connection.Write(append(text, '\n'))
	}
	if g.Tool == statusTool {
		defer connection.Close()
		if g, asks := guarded(g.Tool, g.Arguments); asks {
			reply(Answer{Accepted: true})
			report, _ := io.ReadAll(io.LimitReader(in, mostLine))
			s.guard(g, report, connection)
			return
		}
		// The program may run its status command and nothing else, whoever asked it to.
		if !slices.Equal(g.Arguments, []string{"-c", s.d.Status.Command}) {
			reply(Answer{Why: "only the status command runs here"})
			s.tell(Event{Event: "refused", Tool: g.Tool})
			return
		}
		reply(Answer{Accepted: true})
		report, _ := io.ReadAll(io.LimitReader(in, mostLine))
		s.status(report)
		return
	}
	plays := slices.Contains(s.d.Play, g.Tool)
	request, err := understand(g.Arguments, plays)
	if !plays && err == nil {
		_, err = encode(request.Format, 0)
	}
	if err == nil && !plays && !slices.Contains(s.d.Record, g.Tool) {
		err = errors.New("not a sound tool")
	}
	if err != nil {
		reply(Answer{Why: err.Error()})
		connection.Close()
		s.tell(Event{Event: "refused", Tool: g.Tool, Arguments: g.Arguments, Why: err.Error()})
		return
	}
	if request.Ends != "" {
		reply(Answer{Accepted: true, Prints: request.Ends})
		connection.Close()
		return
	}
	if !plays {
		s.device.pickUp()
		defer s.device.putDown()
	}
	s.tell(Event{Event: "tool", Tool: g.Tool, Arguments: g.Arguments, Rate: request.Rate})
	reply(Answer{Accepted: true})
	if plays {
		s.device.play(connection, in, request)
	} else {
		s.device.record(connection, request)
	}
}

func (s *server) links() error {
	folder := filepath.Join(s.folder, "bin")
	self, err := os.Executable()
	if err != nil {
		return err
	}
	if err := os.MkdirAll(folder, 0o700); err != nil {
		return err
	}
	for _, name := range s.d.tools() {
		if err := os.Symlink(self, filepath.Join(folder, name)); err != nil {
			return err
		}
	}
	return nil
}

func environment(folder string) []string {
	kept := []string{}
	for _, one := range os.Environ() {
		if !strings.HasPrefix(one, "PATH=") && !strings.HasPrefix(one, "TERM=") {
			kept = append(kept, one)
		}
	}
	return append(kept, "PATH="+filepath.Join(folder, "bin"), "TERM=xterm-256color")
}

// end stops the program: it refuses what the program still asks for, asks it to quit and then ends it by force. No key
// it presses can approve anything.
func (s *server) end(gone <-chan struct{}) {
	s.mu.Lock()
	s.stopping = true
	s.mu.Unlock()
	if s.prompted() {
		go s.decline()
		for limit := time.Now().Add(allowed(refusalShows)); s.prompted() && time.Now().Before(limit); {
			time.Sleep(glance)
		}
	}
	for _, signal := range []syscall.Signal{syscall.SIGTERM, syscall.SIGKILL} {
		s.signal(signal)
		select {
		case <-gone:
			return
		case <-time.After(allowed(farewell)):
		}
	}
}

func (s *server) signal(signal syscall.Signal) {
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.program > 0 {
		syscall.Kill(-s.program, signal)
	}
}

func serve(d Description, folder string, command []string, in io.Reader, out io.Writer) (int, error) {
	if err := os.MkdirAll(folder, 0o700); err != nil {
		return 1, err
	}
	s := &server{d: d, folder: folder, to: bufio.NewWriterSize(out, 1<<16), seen: map[string]bool{}, born: time.Now()}
	s.device = &Device{tell: s.tell, now: time.Now}
	if err := s.links(); err != nil {
		return 1, err
	}
	listener, err := net.Listen("unix", filepath.Join(folder, "socket"))
	if err != nil {
		return 1, err
	}
	defer listener.Close()
	ours, theirs, err := openTerminal()
	if err != nil {
		return 1, err
	}
	s.ours = ours
	s.screen = &Screen{Progress: s.progress, Reply: func(text string) { ours.WriteString(text) }}
	go func() {
		for {
			connection, err := listener.Accept()
			if err != nil {
				return
			}
			go s.serves(connection)
		}
	}()
	program, err := start(theirs, command, environment(folder))
	theirs.Close()
	if err != nil {
		return 1, err
	}
	s.mu.Lock()
	s.program = program
	s.mu.Unlock()
	gone, code := make(chan struct{}), 0
	go func() {
		code = reap(program)
		close(gone)
	}()
	go s.follow(gone)
	go s.greet(gone)
	go func() {
		buffer := make([]byte, 1<<16)
		for {
			n, err := ours.Read(buffer)
			s.screen.Write(buffer[:n])
			s.look()
			if err != nil {
				return
			}
		}
	}()
	go func() {
		lines := bufio.NewScanner(in)
		lines.Buffer(make([]byte, 1<<16), mostLine)
		for lines.Scan() {
			s.order(lines.Bytes())
		}
		s.end(gone)
	}()
	<-gone
	s.tell(Event{Event: "exited"})
	return code, nil
}
