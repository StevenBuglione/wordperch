package main

import (
	"encoding/json"
	"io"
	"net"
	"sync"
	"time"
)

const (
	// How often the microphone hands the program a piece.
	beat = 10 * time.Millisecond
	// The most of the reader's voice that may wait. More means the program fell behind, and old words are dropped
	// rather than making every later word late.
	mostWaiting = 400 * time.Millisecond
	// How much of the reader's voice is collected before it is handed on, so that an uneven network doesn't cut holes
	// into words. It holds almost two of the browser's pieces of 43 ms, so one that comes 40 ms late leaves no hole.
	cushion = 80 * time.Millisecond
	// How long the speaker must be still before the program counts as having finished talking.
	pause = 350 * time.Millisecond
	// The most sound one message carries.
	piece = 40 * time.Millisecond
)

func samples(length time.Duration, rate int) int {
	return int(length * time.Duration(rate) / time.Second)
}

// Device is the sound device the container doesn't have: it lends the program the reader's microphone and passes on
// what the program plays.
type Device struct {
	// telling is held from a decision about the program's sound until WordPerch was told, so that it hears everything in
	// the order it happened. It is taken before mu.
	telling sync.Mutex
	mu      sync.Mutex
	waiting []float64
	// flowing is set while a voice is being handed on, and since is when the first of it arrived.
	flowing  bool
	since    time.Time
	talkOver bool
	open     int
	// closed is when the program last put its microphone down.
	closed time.Time
	// speaking lasts from the program's first sound until pause after its last.
	speaking bool
	ends     time.Time
	// hushed is set when the reader stops an answer. What is left of it is thrown away, however late it comes. Only
	// the reader's next words, after the answer has gone still, let the program be heard again.
	hushed, answered bool
	lastSound        time.Time

	tell func(Event)
	now  func() time.Time
}

// Greeting is the first line a tool sends: which tool it is and how it was started.
type Greeting struct {
	Tool      string   `json:"tool"`
	Arguments []string `json:"arguments"`
}

// listening reports whether the program holds the microphone, and since when it hasn't.
func (d *Device) listening() (bool, time.Time) {
	d.mu.Lock()
	defer d.mu.Unlock()
	return d.open > 0, d.closed
}

// hear takes the reader's voice.
func (d *Device) hear(voice []float64) {
	d.mu.Lock()
	defer d.mu.Unlock()
	if d.speaking && !d.talkOver && !d.hushed {
		return
	}
	if d.hushed && !quiet(voice) {
		d.answered = true
	}
	if d.open == 0 {
		return
	}
	if len(d.waiting) == 0 {
		d.since = d.now()
	}
	d.waiting = append(d.waiting, voice...)
	if most := samples(mostWaiting, ourRate); len(d.waiting) > most {
		d.waiting = append([]float64(nil), d.waiting[len(d.waiting)-most:]...)
	}
}

func (d *Device) take(count int) []float64 {
	d.mu.Lock()
	defer d.mu.Unlock()
	out := make([]float64, count)
	if !d.flowing && len(d.waiting) < samples(cushion, ourRate) && d.now().Sub(d.since) < cushion {
		return out
	}
	taken := copy(out, d.waiting)
	d.flowing = taken == count
	d.waiting = append([]float64(nil), d.waiting[taken:]...)
	return out
}

// hush throws away the rest of the answer being played. Nothing of it is told after hush returns.
func (d *Device) hush() {
	d.telling.Lock()
	defer d.telling.Unlock()
	d.mu.Lock()
	defer d.mu.Unlock()
	d.hushed, d.answered = true, false
	d.waiting = nil
}

func (d *Device) setTalkOver(on bool) {
	d.mu.Lock()
	defer d.mu.Unlock()
	d.talkOver = on
}

// settle notices when the program has stopped talking.
func (d *Device) settle() {
	d.telling.Lock()
	defer d.telling.Unlock()
	d.mu.Lock()
	now := d.now()
	d.forgive(now)
	finished := d.speaking && now.Sub(d.ends) >= pause && now.Sub(d.lastSound) >= pause
	if finished {
		d.speaking = false
	}
	d.mu.Unlock()
	if finished {
		d.tell(Event{Event: "speaking", On: false})
	}
}

// forgive lets the program be heard again once a stopped answer has gone still and the reader has spoken.
func (d *Device) forgive(now time.Time) {
	if d.hushed && d.answered && now.Sub(d.lastSound) >= pause {
		d.hushed = false
	}
}

// say passes on a piece of what the program plays, and reports whether anyone hears it.
func (d *Device) say(voice []float64, length time.Duration) bool {
	d.telling.Lock()
	defer d.telling.Unlock()
	d.mu.Lock()
	now, still := d.now(), quiet(voice)
	// The next answer may begin before settle has looked.
	d.forgive(now)
	if !still {
		d.lastSound = now
	}
	if d.hushed {
		d.mu.Unlock()
		return false
	}
	begins := !d.speaking && !still
	if begins {
		d.speaking = true
		d.ends = now
	}
	heard := d.speaking
	if heard && !still {
		if d.ends.Before(now) {
			d.ends = now
		}
		d.ends = d.ends.Add(length)
	}
	d.mu.Unlock()
	if begins {
		d.tell(Event{Event: "speaking", On: true})
	}
	if heard && len(voice) > 0 {
		pcm, _ := ours.bytes(voice)
		d.tell(Event{Event: "sound", Pcm: pcm})
	}
	return true
}

// pickUp opens the microphone. WordPerch is told of it afterwards, so nothing the reader says then is lost.
func (d *Device) pickUp() {
	d.mu.Lock()
	defer d.mu.Unlock()
	d.open++
	d.waiting = nil
}

func (d *Device) putDown() {
	d.mu.Lock()
	defer d.mu.Unlock()
	d.open--
	d.closed = d.now()
}

// record hands the program the reader's voice until it hangs up.
func (d *Device) record(connection net.Conn, r Request) {
	defer connection.Close()
	change := resampler(ourRate, r.Rate)
	ticker := time.NewTicker(beat)
	defer ticker.Stop()
	started, given := time.Now(), 0
	for range ticker.C {
		due := samples(time.Since(started), ourRate) - given
		given += due
		out, err := r.bytes(change.push(d.take(due)))
		if err != nil {
			return
		}
		connection.SetWriteDeadline(time.Now().Add(time.Second))
		if _, err := connection.Write(out); err != nil {
			return
		}
	}
}

func (d *Device) play(connection net.Conn, from io.Reader, r Request) {
	defer connection.Close()
	var held []byte
	buffer := make([]byte, 1<<15)
	for !r.Raw {
		n, err := from.Read(buffer)
		held = append(held, buffer[:n]...)
		length, wrong := r.header(held)
		if wrong != nil {
			d.tell(Event{Event: "refused", Tool: "play", Why: wrong.Error()})
			return
		}
		if length > 0 {
			held, r.Raw = held[length:], true
		} else if err != nil {
			return
		}
	}
	change := resampler(r.Rate, ourRate)
	most := samples(piece, r.Rate) * r.frame()
	// What was played so far would end at this time, on a speaker that plays at the right speed.
	until := time.Now()
	var ended error
	for {
		for len(held) >= r.frame() {
			var voice []float64
			size := min(len(held)/r.frame()*r.frame(), most)
			voice, _ = r.mono(held[:size])
			held = held[size:]
			length := time.Duration(len(voice)) * time.Second / time.Duration(r.Rate)
			if !d.say(change.push(voice), length) {
				until = time.Now()
				continue
			}
			if now := time.Now(); until.Before(now) {
				until = now
			}
			until = until.Add(length)
			// A real speaker takes sound only as fast as it plays it, and programs rely on that.
			time.Sleep(time.Until(until) - r.Ahead)
		}
		if ended != nil {
			// paplay ends when the last sound has been played.
			time.Sleep(time.Until(until))
			return
		}
		var n int
		n, ended = from.Read(buffer)
		held = append(held, buffer[:n]...)
	}
}

func greeting(line []byte) (Greeting, error) {
	var g Greeting
	return g, json.Unmarshal(line, &g)
}
