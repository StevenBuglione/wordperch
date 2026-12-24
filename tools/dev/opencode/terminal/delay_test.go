package main

import (
	"fmt"
	"os"
	"runtime"
	"slices"
	"testing"
	"time"
)

const (
	rounds = 8
	// What the terminal may add each way. It adds its cushion on the way in and about 2 ms on the way out.
	mostAdded = cushion + 30*time.Millisecond
	// A machine that wakes a sleeping program this much too late, one time in ten, can't judge a delay.
	mostLate = 5 * time.Millisecond
)

// lateness watches how late this machine wakes a program that sleeps, until it is asked.
func lateness() func() time.Duration {
	stop, late := make(chan struct{}), make(chan []time.Duration)
	go func() {
		all := []time.Duration{}
		for {
			select {
			case <-stop:
				late <- all
				return
			default:
			}
			asleep := time.Now()
			time.Sleep(mostLate)
			all = append(all, time.Since(asleep)-mostLate)
		}
	}()
	return func() time.Duration {
		close(stop)
		all := <-late
		slices.Sort(all)
		return all[len(all)*9/10]
	}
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

// The delay the terminal adds, each way: from handing it a reader's sound until the program has it, and from the
// program's first sound until WordPerch has it. This is the one test that needs real time, so it runs alone, before the
// parallel ones. A machine too busy to judge may still pass it, but not fail it.
func TestTheAddedDelayIsSmall(t *testing.T) {
	c := dial(t, "", description())
	c.begin()
	late := lateness()
	in, out := []time.Duration{}, []time.Duration{}
	for round := range rounds {
		asked := time.Now()
		c.talk(tone(440, 60*time.Millisecond))
		c.until("the answer's sound", is("sound"))
		heard := time.Now()
		first := func(what string) time.Time {
			c.wrote(what, round+1)
			return time.Unix(0, int64(c.logged(what)[round]["at"].(float64)))
		}
		in = append(in, first("heard").Sub(asked))
		out = append(out, heard.Sub(first("speaks")))
		c.until("the end of the answer", func(e Event) bool { return e.Event == "speaking" && !e.On })
		c.wrote("spoke", round+1)
	}
	slices.Sort(in)
	slices.Sort(out)
	wakes, middle := late(), rounds/2
	load, _ := os.ReadFile("/proc/loadavg")
	about := fmt.Sprintf("to the program: median %v, worst %v; from the program: median %v, worst %v; this machine wakes up to %v late, load %.5s on %d processors",
		in[middle], in[rounds-1], out[middle], out[rounds-1], wakes, load, runtime.NumCPU())
	if in[middle] <= mostAdded && out[middle] <= mostAdded {
		t.Log(about)
		return
	}
	if wakes > mostLate {
		t.Skip("not judged, the machine is too busy: " + about)
	}
	t.Fatal("too slow: " + about)
}
