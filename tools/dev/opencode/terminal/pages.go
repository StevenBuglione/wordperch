package main

import (
	"errors"
	"slices"
	"strings"
	"time"
)

// Page is a screen a program shows before it is ready, that the manifest knows word for word.
type Page struct {
	Name string `json:"name"`
	// Shows are the exact words that must all be there. The first is what the page is recognised by.
	Shows []string `json:"shows"`
	// Press is the named key that ends the page.
	Press string `json:"press"`
	Box   *Box   `json:"box,omitempty"`
}

// Box is a checkbox on a page that only the reader may answer, and the button that sends the page.
type Box struct {
	Text   string   `json:"text"`
	Ticked string   `json:"ticked"`
	Hint   string   `json:"hint"`
	Toggle string   `json:"toggle"`
	Focus  string   `json:"focus"`
	Moves  []string `json:"moves"`
	Button string   `json:"button"`
	Others []string `json:"others"`
}

// The only keys a page can be answered with.
var named = map[string]string{"enter": "\r", "space": " ", "tab": "\t",
	"up": "\x1b[A", "down": "\x1b[B", "right": "\x1b[C", "left": "\x1b[D"}

// The checks a page can fail. They are reported by name, never with what was on the screen.
const (
	checkWording = "wording"
	checkMark    = "mark"
	checkRest    = "rest"
	checkFocus   = "focus"
	checkStays   = "stays"
	checkAgain   = "again"
)

const (
	// How long the program may take to show what a key did.
	mostSettling = 2 * time.Second
	longestMark  = 3
)

func (p Page) check() error {
	keys := []string{p.Press}
	if p.Box != nil {
		keys = append(append(keys, p.Box.Toggle), p.Box.Moves...)
		if p.Box.Text == "" || p.Box.Ticked == "" || p.Box.Hint == "" || p.Box.Focus == "" || p.Box.Button == "" {
			return errors.New("a page's box leaves something out")
		}
	}
	unknown := func(key string) bool { return named[key] == "" }
	if p.Name == "" || len(p.Shows) == 0 || p.Shows[0] == "" || slices.ContainsFunc(keys, unknown) {
		return errors.New("a page leaves something out")
	}
	return nil
}

func (v *View) shows(all []string) bool {
	text := v.Text()
	return !slices.ContainsFunc(all, func(one string) bool { return !strings.Contains(text, one) })
}

// mark is what stands between the focus sign and the box's own words, such as [x].
func (v *View) mark(b *Box) (string, bool) {
	row, col, found := v.find(b.Text)
	if !found {
		return "", false
	}
	mark := strings.TrimSpace(v.line(row, 0, col))
	mark = strings.TrimSpace(strings.TrimPrefix(mark, b.Focus))
	return mark, mark != "" && len([]rune(mark)) <= longestMark
}

// rest is the page from its title down without the mark.
func (v *View) rest(p Page) string {
	top, _, found := v.find(p.Shows[0])
	row, col, boxed := v.find(p.Box.Text)
	if !found || !boxed {
		return ""
	}
	lines := []string{}
	for r := top; r < rows; r++ {
		if r == row {
			lines = append(lines, v.line(r, col, columns))
		} else {
			lines = append(lines, v.line(r, 0, columns))
		}
	}
	return strings.Join(lines, "\n")
}

func (v *View) marked(b *Box, text string) bool {
	row, col, found := v.find(text)
	return found && strings.HasSuffix(strings.TrimSpace(v.line(row, 0, col)), b.Focus)
}

func (v *View) onBox(b *Box) bool {
	row, col, found := v.find(b.Text)
	return found && strings.HasPrefix(strings.TrimSpace(v.line(row, 0, col)), b.Focus)
}

// onButton says whether the button has the focus: by the focus sign in front of it, or because it alone looks
// different than before the focus moved. Either way the box must have lost the sign.
func (v *View) onButton(b *Box, before *View) bool {
	if v.onBox(b) {
		return false
	}
	changed := func(text string) bool {
		now, there := v.style(text)
		then, was := before.style(text)
		return !there || !was || !slices.Equal(now, then)
	}
	if slices.ContainsFunc(b.Others, func(other string) bool { return changed(other) || v.marked(b, other) }) {
		return false
	}
	_, _, there := v.find(b.Button)
	return there && (v.marked(b, b.Button) || changed(b.Button))
}

// settles waits until the screen is as expected.
func (s *server) settles(limit time.Duration, expected func(*View) bool) bool {
	for end := time.Now().Add(allowed(limit)); ; time.Sleep(glance) {
		view := s.screen.View()
		if expected(&view) {
			return true
		}
		if time.Now().After(end) || !s.greeting() {
			return false
		}
	}
}

func (s *server) key(name string) {
	s.typing.Lock()
	defer s.typing.Unlock()
	time.Sleep(keystroke)
	s.ours.WriteString(named[name])
}

// greeting says whether the program is still on its way to being ready.
func (s *server) greeting() bool {
	s.mu.Lock()
	defer s.mu.Unlock()
	return s.asked.IsZero() && !s.stopping && !s.failed
}

// turn answers one page and returns the check that failed, if any.
func (s *server) turn(p Page) string {
	if !s.settles(mostSettling, func(v *View) bool { return v.shows(p.Shows) }) {
		return checkWording
	}
	sent := func(*View) bool { return true }
	if p.Box != nil {
		failed, ready := s.tick(p)
		if failed != "" {
			return failed
		}
		sent = ready
	}
	view := s.screen.View()
	if !s.greeting() || !sent(&view) {
		return checkRest
	}
	s.key(p.Press)
	if !s.settles(seconds(s.d.Patience), func(v *View) bool { return !v.shows(p.Shows[:1]) }) {
		return checkStays
	}
	return ""
}

// tick makes the box match the reader's answer and moves to the button. The program's mark for an empty box isn't
// known beforehand: it is whatever replaces the known tick when the box is toggled, with everything else unchanged.
// It returns the last check to make before the page is sent.
func (s *server) tick(p Page) (string, func(*View) bool) {
	b := p.Box
	if !s.settles(mostSettling, func(v *View) bool { return v.shows([]string{b.Hint}) && v.onBox(b) }) {
		return checkMark, nil
	}
	first := s.screen.View()
	mark, found := first.mark(b)
	if !found {
		return checkMark, nil
	}
	toggle := func() string {
		s.key(b.Toggle)
		before := mark
		if !s.settles(mostSettling, func(v *View) bool {
			now, there := v.mark(b)
			mark = now
			return there && now != before
		}) {
			return checkMark
		}
		if !s.settles(mostSettling, func(v *View) bool { return v.rest(p) == first.rest(p) }) {
			return checkRest
		}
		return ""
	}
	empty := ""
	if mark != b.Ticked {
		empty = mark
		if failed := toggle(); failed != "" {
			return failed, nil
		}
		if mark != b.Ticked {
			return checkMark, nil
		}
	}
	if !*s.d.Answer {
		if failed := toggle(); failed != "" {
			return failed, nil
		}
		if mark == b.Ticked || empty != "" && mark != empty {
			return checkMark, nil
		}
	}
	final := mark
	ready := func(v *View) bool {
		now, there := v.mark(b)
		return there && now == final && v.shows(p.Shows) && v.onButton(b, &first)
	}
	for _, move := range b.Moves {
		s.key(move)
		if s.settles(mostSettling/4, ready) {
			return "", ready
		}
	}
	return checkFocus, nil
}

// greet answers the pages the manifest knows, in any order and each once, until the program is ready. Any other screen
// that keeps it from getting ready ends the conversation.
func (s *server) greet(gone <-chan struct{}) {
	answered := map[string]bool{}
	last, text := "", ""
	still, since := time.Now(), time.Now()
	ticker := time.NewTicker(glance)
	defer ticker.Stop()
	for {
		select {
		case <-gone:
			return
		case <-ticker.C:
		}
		if !s.greeting() {
			return
		}
		view := s.screen.View()
		at := slices.IndexFunc(s.d.Pages, func(p Page) bool { return view.shows(p.Shows[:1]) })
		if at < 0 {
			s.mu.Lock()
			reported := s.state.State != ""
			s.mu.Unlock()
			if now := view.Text(); now != text || !reported {
				text, still = now, time.Now()
			}
			if !reported {
				since = time.Now()
			}
			patience := allowed(seconds(s.d.Patience))
			if time.Since(still) > patience || time.Since(since) > 2*patience {
				s.fail(whyPage, last)
				return
			}
			continue
		}
		page := s.d.Pages[at]
		if answered[page.Name] {
			s.fail(whyChanged, page.Name+": "+checkAgain)
			return
		}
		if page.Box != nil && s.d.Answer == nil {
			s.fail(whyQuestion, page.Name)
			return
		}
		s.mu.Lock()
		s.turning = true
		s.mu.Unlock()
		if failed := s.turn(page); failed != "" {
			if s.greeting() {
				s.fail(whyChanged, page.Name+": "+failed)
			}
			return
		}
		answered[page.Name], last = true, page.Name
		still, since = time.Now(), time.Now()
		about := Event{Event: "page", Line: page.Name}
		if page.Box != nil {
			about.Event = "answered"
		}
		s.tell(about)
		s.mu.Lock()
		held := s.held
		s.turning, s.held = false, nil
		s.mu.Unlock()
		if held != nil && held.State != "" {
			s.tell(*held)
		}
	}
}
