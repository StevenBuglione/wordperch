package main

import (
	"bufio"
	"encoding/json"
	"errors"
	"fmt"
	"net"
	"os"
	"sync"
	"time"
)

const (
	programSocket = "program.sock"
	visitorSocket = "visitors.sock"
	longestLine   = 2 << 20
	answersWithin = 10 * time.Second
)

var errAway = errors.New("the server isn't there")

// reaches a socket through its folder, since a socket's own path may only be 107 bytes long.
func reachSocket(folder, name string) (net.Conn, error) {
	dir, err := os.Open(folder)
	if err != nil {
		return nil, err
	}
	defer dir.Close()
	return net.DialTimeout("unix", fmt.Sprintf("/proc/self/fd/%d/%s", dir.Fd(), name), answersWithin)
}

// link is the conversation with the server. It outlives any one connection: the server restarts when its address
// changes, and the address has to stay up meanwhile.
type link struct {
	mu    sync.Mutex
	conn  net.Conn
	waits []chan error
	last  *report
}

func (l *link) opened(conn net.Conn) error {
	l.mu.Lock()
	defer l.mu.Unlock()
	l.conn = conn
	return l.write(said{Hello: &hello{Protocol: protocol}})
}

func (l *link) closed() {
	l.mu.Lock()
	defer l.mu.Unlock()
	if l.conn != nil {
		l.conn.Close()
		l.conn = nil
	}
	for _, wait := range l.waits {
		wait <- errAway
	}
	l.waits = nil
}

func (l *link) write(what said) error {
	if l.conn == nil {
		return errAway
	}
	line, err := json.Marshal(what)
	if err != nil {
		return err
	}
	l.conn.SetWriteDeadline(time.Now().Add(answersWithin))
	_, err = l.conn.Write(append(line, '\n'))
	return err
}

// report tells the server how the address is doing, and says it again to a server that has just started.
func (l *link) report(now report) {
	l.mu.Lock()
	defer l.mu.Unlock()
	l.last = &now
	l.write(said{Now: &now})
}

func (l *link) again() {
	l.mu.Lock()
	defer l.mu.Unlock()
	if l.last != nil {
		l.write(said{Now: l.last})
	}
}

// keep has the server seal one value, and returns once it is on the disk.
func (l *link) keep(name string, value *string) error {
	wait := make(chan error, 1)
	l.mu.Lock()
	err := l.write(said{Keep: &keep{Name: name, Value: value}})
	if err == nil {
		l.waits = append(l.waits, wait)
	}
	l.mu.Unlock()
	if err != nil {
		return err
	}
	select {
	case err = <-wait:
		return err
	case <-time.After(answersWithin):
		return errAway
	}
}

func (l *link) answered(err error) {
	l.mu.Lock()
	defer l.mu.Unlock()
	if len(l.waits) > 0 {
		l.waits[0] <- err
		l.waits = l.waits[1:]
	}
}

// hear reads what the server says until it goes away.
func hear(conn net.Conn, each func(told) bool) {
	lines := bufio.NewScanner(conn)
	lines.Buffer(nil, longestLine)
	for lines.Scan() {
		var heard told
		if json.Unmarshal(lines.Bytes(), &heard) != nil || !each(heard) {
			return
		}
	}
}
