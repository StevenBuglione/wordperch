// The program that gives a WordPerch server its secure address. It signs in to the person's own Tailscale, holds the
// address and passes each visitor to the server beside it. See docs/v2.0/platform/server-address.md.
package main

import (
	"fmt"
	"net"
	"net/http"
	"os"
	"os/signal"
	"path/filepath"
	"syscall"
	"time"

	"tailscale.com/envknob"
)

const (
	comesBackIn = 500 * time.Millisecond
	waitsFor    = time.Minute
)

func main() {
	folder := os.Getenv("WORDPERCH_ADDRESS_DIR")
	if len(os.Args) != 1 || !filepath.IsAbs(folder) {
		fmt.Fprintln(os.Stderr, "WordPerch starts this program by itself. Turn the secure address on in Your server.")
		os.Exit(2)
	}
	envknob.SetNoLogsNoSupport()
	ends := make(chan os.Signal, 1)
	signal.Notify(ends, syscall.SIGTERM, syscall.SIGINT)
	os.Exit(run(folder, realPlace(), ends))
}

type session struct {
	folder string
	place  place
	link   link
	keeper *keeper
	maker  *maker
	over   bool
	failed bool
}

func run(folder string, at place, ends <-chan os.Signal) int {
	s := &session{folder: folder, place: at}
	syscall.Umask(0o077)
	http.DefaultClient.Transport = oneRefusal{http.DefaultTransport}
	alone := time.Now()
	for !s.over {
		conn, err := reachSocket(folder, programSocket)
		if err == nil {
			s.talk(conn, ends)
			alone = time.Now()
		} else if s.maker == nil && time.Since(alone) > waitsFor {
			note("The server isn't there.")
			return 1
		}
		if s.over {
			break
		}
		select {
		case <-ends:
			s.end(false)
		case <-time.After(comesBackIn):
		}
	}
	if s.failed {
		return 1
	}
	return 0
}

func note(text string) { fmt.Fprintln(os.Stderr, text) }

func (s *session) end(forget bool) {
	s.over = true
	if s.maker != nil {
		s.maker.close(forget)
		s.maker = nil
	}
}

func (s *session) talk(conn net.Conn, ends <-chan os.Signal) {
	defer s.link.closed()
	if s.link.opened(conn) != nil {
		return
	}
	heard := make(chan told)
	left := make(chan struct{})
	defer close(left)
	go func() {
		defer close(heard)
		hear(conn, func(what told) bool {
			switch {
			case what.Kept != nil:
				s.link.answered(nil)
			case what.Refused != nil:
				s.link.answered(errNotKept)
			default:
				select {
				case heard <- what:
				case <-left:
					return false
				}
			}
			return true
		})
	}()
	first := true
	for {
		select {
		case <-ends:
			s.end(false)
			return
		case what, more := <-heard:
			switch {
			case !more:
				return
			case what.Stop != nil:
				note("The secure address was turned off.")
				s.end(what.Stop.Forget)
				return
			case what.Work != nil && !s.works(*what.Work, first):
				return
			}
			first = false
		}
	}
}

func (s *session) works(wanted work, first bool) bool {
	if s.maker != nil {
		s.keeper.catchUp(wanted.State)
		s.link.again()
		s.maker.turn(wanted.Reach, !first)
		return true
	}
	s.keeper = newKeeper(&s.link, wanted.State)
	s.link.report(report{Phase: starting})
	maker, err := newMaker(s.folder, wanted, s.keeper, s.tells, s.place)
	if err != nil {
		note("The secure address couldn't be started.")
		why := programStopped
		if s.keeper.isFailing() {
			why = notKept
		}
		s.link.report(report{Phase: inTrouble, Trouble: why})
		s.over, s.failed = true, true
		return false
	}
	s.maker = maker
	return true
}

var spoken = map[phase]string{
	starting:      "Reaching Tailscale.",
	signIn:        "Waiting for someone to sign in to Tailscale.",
	approve:       "Waiting for an approval in Tailscale.",
	approvePublic: "Waiting for the public address to be allowed in Tailscale.",
	certificate:   "Asking for the certificate.",
	checking:      "Checking the address.",
	ready:         "The secure address is ready.",
	inTrouble:     "The secure address has a problem: ",
}

func (s *session) tells(now report) {
	note(spoken[now.Phase] + string(now.Trouble))
	s.link.report(now)
}
