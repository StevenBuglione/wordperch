package main

import (
	"math"
	"net"
	"strings"
	"sync"
	"testing"
	"testing/synctest"
	"time"
)

// These tests run the sound device on synctest's clock, which moves only when every goroutine waits. How busy the
// machine is can't change what they hear, so they expect every sample.

// shapes are the ways a program may ask for its microphone and speaker.
var shapes = []string{
	"--raw --rate=24000 --channels=1 --format=s16le --latency-msec=100",
	"--rate=48000 --channels=2 --format=s16le --raw",
	"--raw --rate=16000 --format s16le --channels 1 --stream-name=voice --property=media.role=phone",
	"--raw --rate=44100 --channels=1 --format=s16ne --latency=4410",
}

func shape(t *testing.T, arguments string) Request {
	t.Helper()
	r, err := understand(strings.Fields(arguments), true)
	if err != nil {
		t.Fatal(err)
	}
	return r
}

type heard struct {
	Event
	at time.Time
}

// room is the device with what WordPerch hears from it and what the program hears through it.
type room struct {
	device *Device
	mu     sync.Mutex
	events []heard
	// program is the reader's voice as the program got it, at our rate or its own, and first is when its first sound came.
	program []float64
	first   time.Time
}

func enter(t *testing.T, microphone Request) *room {
	t.Helper()
	r := &room{}
	r.device = &Device{now: time.Now, tell: func(e Event) {
		r.mu.Lock()
		defer r.mu.Unlock()
		r.events = append(r.events, heard{e, time.Now()})
	}}
	ours, theirs := net.Pipe()
	r.device.pickUp()
	var running sync.WaitGroup
	running.Go(func() {
		defer r.device.putDown()
		r.device.record(ours, microphone)
	})
	running.Go(func() {
		var held []byte
		buffer := make([]byte, 1<<14)
		for {
			n, err := theirs.Read(buffer)
			var voice []float64
			voice, held = microphone.mono(append(held, buffer[:n]...))
			r.mu.Lock()
			if r.first.IsZero() && !quiet(voice) {
				r.first = time.Now()
			}
			r.program = append(r.program, voice...)
			r.mu.Unlock()
			if err != nil {
				return
			}
		}
	})
	done := make(chan struct{})
	running.Go(func() {
		ticker := time.NewTicker(glance)
		defer ticker.Stop()
		for {
			select {
			case <-done:
				return
			case <-ticker.C:
				r.device.settle()
			}
		}
	})
	t.Cleanup(func() {
		close(done)
		theirs.Close()
		running.Wait()
	})
	return r
}

// asks hands the reader's voice over in pieces of 20 ms, each as late as late says.
func (r *room) asks(voice []float64, late func(int) time.Duration) {
	step, start := samples(20*time.Millisecond, ourRate), time.Now()
	for i := 0; len(voice) > 0; i++ {
		time.Sleep(time.Until(start.Add(time.Duration(i)*20*time.Millisecond + late(i))))
		n := min(step, len(voice))
		r.device.hear(voice[:n])
		voice = voice[n:]
	}
}

func punctual(int) time.Duration { return 0 }

// answers plays a tone as a program does, as fast as the speaker takes it, and returns when it has been played.
func (r *room) answers(t *testing.T, q Request, frequency int, length time.Duration, stalls time.Duration) {
	t.Helper()
	ours, theirs := net.Pipe()
	played := make(chan struct{})
	go func() {
		defer close(played)
		r.device.play(ours, ours, q)
	}()
	total := samples(length, q.Rate)
	for i := 0; i < total; {
		piece := []float64{}
		for ; i < total && len(piece) < q.Rate/50; i++ {
			piece = append(piece, 0.3*math.Sin(2*math.Pi*float64(frequency)*float64(i)/float64(q.Rate)))
		}
		pcm, err := q.bytes(piece)
		if err != nil {
			t.Error(err)
		}
		if _, err := theirs.Write(pcm); err != nil {
			break
		}
		if i >= total/2 && stalls > 0 {
			time.Sleep(stalls)
			stalls = 0
		}
	}
	theirs.Close()
	<-played
}

func (r *room) told() []heard {
	r.mu.Lock()
	defer r.mu.Unlock()
	return append([]heard(nil), r.events...)
}

func (r *room) got() []float64 {
	r.mu.Lock()
	defer r.mu.Unlock()
	return append([]float64(nil), r.program...)
}

// spoken is all sound WordPerch got after so many events, and how often the program began and stopped.
func (r *room) spoken(after int) (voice []float64, begun, ended int) {
	for _, e := range r.told()[after:] {
		sound, _ := ours.mono(e.Pcm)
		voice = append(voice, sound...)
		if e.Event.Event == "speaking" {
			if e.On {
				begun++
			} else {
				ended++
			}
		}
	}
	return voice, begun, ended
}

// trimmed is the sound without the silence around it.
func trimmed(voice []float64) []float64 {
	first, last := 0, len(voice)
	for first < last && math.Abs(voice[first]) <= silent {
		first++
	}
	for last > first && math.Abs(voice[last-1]) <= silent {
		last--
	}
	return voice[first:last]
}

// whole fails unless the sound is this tone at this length, without a hole or a repeat. A resampler holds back the last
// few samples, or rings on for as many.
func whole(t *testing.T, voice []float64, rate, frequency int, length time.Duration) {
	t.Helper()
	voice = trimmed(voice)
	few := 2 * reach * max(1, rate/16000)
	if want := samples(length, rate); len(voice) > want+few || len(voice) < want-few-rate/frequency {
		t.Errorf("%d samples at %d a second, not %d", len(voice), rate, want)
	}
	if got := pitch(voice, rate); math.Abs(got-float64(frequency)) > float64(frequency)/200 {
		t.Errorf("heard %.1f Hz, not %d", got, frequency)
	}
	// Inside a tone two neighbours are never further apart than its steepest slope.
	steepest := 0.3 * 2 * math.Pi * float64(frequency) / float64(rate) * 1.2
	for i := 1; i < len(voice); i++ {
		if math.Abs(voice[i]-voice[i-1]) > steepest+0.001 {
			t.Fatalf("the sound jumps at sample %d of %d", i, len(voice))
		}
	}
}

func TestTheReadersSentenceReachesTheProgramWholeHoweverUnevenlyItArrives(t *testing.T) {
	uneven := func(i int) time.Duration { return []time.Duration{0, 25, 5, 30, 0, 18}[i%6] * time.Millisecond }
	for _, arguments := range shapes {
		for name, late := range map[string]func(int) time.Duration{"punctual": punctual, "uneven": uneven} {
			synctest.Test(t, func(t *testing.T) {
				r, q := enter(t, shape(t, arguments)), shape(t, arguments)
				time.Sleep(333 * time.Millisecond)
				asked := time.Now()
				r.asks(tone(440, 600*time.Millisecond), late)
				time.Sleep(200 * time.Millisecond)
				whole(t, r.got(), q.Rate, 440, 600*time.Millisecond)
				if delay := r.first.Sub(asked); delay > cushion+2*beat {
					t.Errorf("%s, %s: the program heard the reader after %v", arguments, name, delay)
				}
			})
		}
	}
}

// A browser sends 1024 samples at a time. A hole in a word can make the program believe the reader has finished.
func TestTheBrowsersPiecesLeaveNoHolesWhenTheyComeLate(t *testing.T) {
	const size = 1024
	sentence := tone(440, 3*time.Second)
	for most := range 3 {
		synctest.Test(t, func(t *testing.T) {
			r := enter(t, ours)
			time.Sleep(333 * time.Millisecond)
			began := time.Now()
			for i := 0; (i+1)*size <= len(sentence); i++ {
				at := time.Duration(i+1)*size*time.Second/ourRate + time.Duration(i*7%(most+1))*20*time.Millisecond
				time.Sleep(time.Until(began.Add(at)))
				r.device.hear(sentence[i*size : (i+1)*size])
			}
			time.Sleep(200 * time.Millisecond)
			whole(t, r.got(), ourRate, 440, time.Duration(len(sentence)/size*size)*time.Second/ourRate)
		})
	}
}

func TestAProgramThatFallsBehindMissesOldWordsNotNewOnes(t *testing.T) {
	synctest.Test(t, func(t *testing.T) {
		r := enter(t, ours)
		time.Sleep(time.Second)
		r.device.hear(append(tone(900, 300*time.Millisecond), tone(440, mostWaiting)...))
		time.Sleep(time.Second)
		whole(t, r.got(), ourRate, 440, mostWaiting)
	})
}

func TestAnAnswerIsPassedOnWholeAtTheSpeedItIsSpoken(t *testing.T) {
	for _, arguments := range shapes {
		synctest.Test(t, func(t *testing.T) {
			r, q := enter(t, ours), shape(t, arguments)
			began := time.Now()
			r.answers(t, q, 440, 2*time.Second, 0)
			if took := time.Since(began); took < 1990*time.Millisecond || took > 2010*time.Millisecond {
				t.Errorf("%s: two seconds were played in %v", arguments, took)
			}
			time.Sleep(time.Second)
			voice, begun, ended := r.spoken(0)
			whole(t, voice, ourRate, 440, 2*time.Second)
			all := r.told()
			if begun != 1 || ended != 1 || !all[0].On || all[0].at.Sub(began) > time.Millisecond {
				t.Errorf("%s: began %d times, first after %v, and ended %d times", arguments, begun, all[0].at.Sub(began), ended)
			}
			if after := all[len(all)-1].at.Sub(began) - 2*time.Second; after < pause || after > pause+2*glance {
				t.Errorf("%s: the end was noticed after %v", arguments, after)
			}
		})
	}
}

func TestAnAnswerThatStallsIsStillHeardWhole(t *testing.T) {
	for stall, turns := range map[time.Duration]int{300 * time.Millisecond: 1, time.Second: 2} {
		synctest.Test(t, func(t *testing.T) {
			r := enter(t, ours)
			r.answers(t, shape(t, shapes[0]), 440, 2*time.Second, stall)
			time.Sleep(time.Second)
			voice, begun, ended := r.spoken(0)
			whole(t, voice, ourRate, 440, 2*time.Second)
			if begun != turns || ended != turns {
				t.Errorf("stalled for %v: began %d times and ended %d times", stall, begun, ended)
			}
		})
	}
}

func TestTheReaderIsNotHeardWhileTheProgramTalksUnlessTheyMayTalkOverIt(t *testing.T) {
	for _, over := range []bool{false, true} {
		synctest.Test(t, func(t *testing.T) {
			r := enter(t, ours)
			r.device.setTalkOver(over)
			go r.answers(t, shape(t, shapes[0]), 440, 2*time.Second, 0)
			time.Sleep(500 * time.Millisecond)
			r.asks(tone(900, 300*time.Millisecond), punctual)
			time.Sleep(500 * time.Millisecond)
			if over {
				whole(t, r.got(), ourRate, 900, 300*time.Millisecond)
			} else if !quiet(r.got()) {
				t.Error("the program heard the reader while it talked")
			}
			time.Sleep(3 * time.Second)
			before := len(r.got())
			r.asks(tone(700, 300*time.Millisecond), punctual)
			time.Sleep(500 * time.Millisecond)
			whole(t, r.got()[before:], ourRate, 700, 300*time.Millisecond)
		})
	}
}

func TestAStoppedAnswerIsNeverHeardAgain(t *testing.T) {
	// The program answers as soon as the stopped answer has been still for long enough, or later. Before that, its sound
	// can't be told from the rest of the stopped one.
	for _, later := range []time.Duration{pause, pause + time.Millisecond, pause + glance, time.Second} {
		synctest.Test(t, func(t *testing.T) {
			r := enter(t, ours)
			gone := make(chan struct{})
			go func() {
				defer close(gone)
				r.answers(t, shape(t, shapes[0]), 440, 5*time.Second, 0)
			}()
			time.Sleep(500 * time.Millisecond)
			r.device.hush()
			stopped, at := len(r.told()), time.Now()
			<-gone
			if took := time.Since(at); took > 200*time.Millisecond {
				t.Errorf("a stopped answer kept the program busy for %v", took)
			}
			still := time.Now()
			r.asks(tone(900, 60*time.Millisecond), punctual)
			time.Sleep(time.Until(still.Add(later)))
			r.answers(t, shape(t, shapes[0]), 900, 300*time.Millisecond, 0)
			time.Sleep(time.Second)
			voice, _, _ := r.spoken(stopped)
			whole(t, voice, ourRate, 900, 300*time.Millisecond)
		})
	}
	synctest.Test(t, func(t *testing.T) {
		r := enter(t, ours)
		r.device.hush()
		time.Sleep(time.Second)
		r.answers(t, shape(t, shapes[0]), 440, 300*time.Millisecond, 0)
		if voice, begun, _ := r.spoken(0); len(voice) != 0 || begun != 0 {
			t.Error("the program was heard before the reader spoke again")
		}
	})
}
