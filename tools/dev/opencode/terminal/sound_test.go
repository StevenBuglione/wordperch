package main

import (
	"math"
	"testing"
	"time"
)

func TestWhatPacatDocumentsIsUnderstood(t *testing.T) {
	for _, one := range []struct {
		arguments []string
		want      Request
	}{
		{nil, Request{Rate: 44100, Channels: 2, Format: "s16le", Volume: 1, Ahead: defaultAhead, Raw: true}},
		{[]string{"--rate=16000", "--channels=1", "--format=s16le", "--latency-msec=40"},
			Request{Rate: 16000, Channels: 1, Format: "s16le", Volume: 1, Ahead: 40 * time.Millisecond, Raw: true}},
		{[]string{"--rate", "24000", "--format", "FLOAT32NE", "--volume=0", "-d", "x", "-v", "-"},
			Request{Rate: 24000, Channels: 2, Format: "float32le", Ahead: defaultAhead, Raw: true}},
	} {
		if got, err := understand(one.arguments, false); err != nil || got != one.want {
			t.Errorf("%q: %+v, %v", one.arguments, got, err)
		}
	}
	for _, wrong := range [][]string{{"--rate=fast"}, {"--format=mp3"}, {"--channels=0"}, {"--exec=sh"}, {"--rate"}} {
		if _, err := understand(wrong, true); err == nil {
			t.Errorf("%q was accepted", wrong)
		}
	}
	if got, _ := understand([]string{"answer.wav"}, true); got.Raw || got.File != "answer.wav" {
		t.Errorf("a file: %+v", got)
	}
}

func TestEveryFormatHoldsTheSameSound(t *testing.T) {
	for name := range widths {
		for _, value := range []float64{0, 0.5, -0.5, 0.01, -0.99} {
			b, err := encode(name, value)
			if name == "ulaw" || name == "alaw" {
				continue
			}
			if err != nil || len(b) != widths[name] || math.Abs(decode(name, b)-value) > 0.01 {
				t.Errorf("%s: %v became %v (%v)", name, value, decode(name, b), err)
			}
		}
	}
	for name, loudest := range map[string][2]byte{"ulaw": {0x80, 0x00}, "alaw": {0xaa, 0x2a}} {
		if up, down := decode(name, loudest[:1]), decode(name, loudest[1:]); up < 0.95 || down > -0.95 {
			t.Errorf("%s: %v and %v", name, up, down)
		}
	}
}

func TestResamplingKeepsTheSoundAndItsLength(t *testing.T) {
	for _, rates := range [][2]int{{24000, 16000}, {48000, 24000}, {44100, 24000}, {8000, 24000}, {24000, 24000}} {
		change := resampler(rates[0], rates[1])
		out := []float64{}
		for i := 0; i < rates[0]; i += 160 {
			piece := make([]float64, 0, 160)
			for j := i; j < min(i+160, rates[0]); j++ {
				piece = append(piece, 0.5*math.Sin(2*math.Pi*440*float64(j)/float64(rates[0])))
			}
			out = append(out, change.push(piece)...)
		}
		if math.Abs(float64(len(out)-rates[1])) > 40 {
			t.Errorf("%v: one second became %d samples", rates, len(out))
		}
		// The very start rings a little, as every filter does.
		out = out[len(out)/10:]
		crossings, loudest := 0, 0.0
		for i := 1; i < len(out); i++ {
			if out[i-1] < 0 && out[i] >= 0 {
				crossings++
			}
			loudest = max(loudest, math.Abs(out[i]))
		}
		if crossings < 394 || crossings > 398 || loudest > 0.53 || loudest < 0.47 {
			t.Errorf("%v: %d Hz at %.2f", rates, crossings, loudest)
		}
	}
	change := resampler(24000, 16000)
	loud := 0.0
	noise := make([]float64, 24000)
	for i := range noise {
		noise[i] = 0.5 * math.Sin(2*math.Pi*11000*float64(i)/24000)
	}
	for _, value := range change.push(noise)[100:] {
		loud = max(loud, math.Abs(value))
	}
	if loud > 0.08 {
		t.Errorf("a pitch the lower rate can't hold came through at %.2f", loud)
	}
}

func TestAPhraseIsFoundWhereverTheProgramPutsIt(t *testing.T) {
	for _, printed := range []string{"\x1b[5;10HStarted voice chat", "\x1b[3;1HStarted\x1b[3;9Hvoice\x1b[4;1H  chat",
		"\x1b[1mStarted\x1b[0m voice\r\nchat", "junk\r\x1b[KStarted voice chat"} {
		s := &Screen{}
		for i := range len(printed) {
			s.Write([]byte{printed[i]})
		}
		if text := s.Text(); text != "Started voice chat" {
			t.Errorf("%q shows %q", printed, text)
		}
	}
	replies, states := "", []int{}
	s := &Screen{Reply: func(text string) { replies += text }, Progress: func(n int) { states = append(states, n) }}
	s.Write([]byte("\x1b[c\x1b]9;4;3;0\x07ab\x1b[6n\x1b]9;4;0\x1b\\"))
	if replies != "\x1b[?62;c\x1b[1;3R" || len(states) != 2 || states[0] != 3 || states[1] != 0 {
		t.Errorf("%q %v", replies, states)
	}
	s.Write([]byte("\x1b[999;999H\x1b[99P\x1b[99@\x1b[99L\x1b[99M\x1b[99X\n\n\x1b[0;0Hx\x1b[-5C\x1b[999999999999B"))
}
