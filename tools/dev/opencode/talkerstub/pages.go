package main

import (
	"fmt"
	"os"
	"strings"
	"time"
)

// The pages Antigravity CLI 1.5.29 shows after the first sign-in, recorded on 24 December 2026 from the real program in a
// sandbox with no network and an invented sign-in. The button with the focus loses its brackets: [Done] becomes " Done "
// in reverse, with the focus sign in front.
const (
	colours = `






Welcome to Antigravity CLI!

Choose your color scheme:        ╭─────────────────────────────────────────────────────────────╮
                                 │ > you: add a greeting function                              │
  > terminal                     │                                                             │
    light                        │   Here's the change:                                        │
    solarized light              │                                                             │
    colorblind-friendly light    │   3     import "fmt"                                        │
    dark                         │   4                                                         │
    solarized dark               │   5  -  func main() {                                       │
    colorblind-friendly dark     │   5  +  func greet(name string) {                           │
    tokyo night                  │   · dim: press Enter to continue                            │
                                 ╰─────────────────────────────────────────────────────────────╯

    [Next]

  ↑/↓ Navigate · enter Confirm`
	question = `






Terms of Service & Data Use

AI coding agents are known to have certain security risks, including autonomous code execution, data exfiltration,
prompt injection and supply chain risks. Ensure that you monitor and verify all actions taken by the agent.

------------------------------------------------------------------------------------------------------------------------

  %s %s Yes, I agree to help improve Antigravity CLI by allowing
      Google to collect and use my Interactions data,
      subject to the Google Antigravity CLI Terms of Service
      and Google Privacy Policy. I understand I can
      choose to opt out later whenever I want via my
      settings.

      Links:
      - Terms of Service: https://antigravity.google/terms
      - Privacy Policy: https://policies.google.com/privacy

  %s    %s


  ↑/↓ Navigate · enter %s`
	news = `What's new
  Something nobody has seen before, for Ada Lovelace
  enter Continue`
)

func draw(page string) {
	fmt.Print("\x1b[2J\x1b[H", strings.ReplaceAll(page, "\n", "\r\n"))
}

// press waits for the next key. What a terminal answers to questions about itself is not a key.
func press() string {
	one := make([]byte, 1)
	next := func() byte {
		if n, err := os.Stdin.Read(one); n == 0 || err != nil {
			os.Exit(0)
		}
		return one[0]
	}
	for {
		first := next()
		if first != 0x1b {
			return string(first)
		}
		text := string(next())
		for {
			final := next()
			text += string(final)
			if final >= 0x40 && final <= 0x7e {
				break
			}
		}
		if len(text) == 2 {
			return text
		}
	}
}

// firstRun goes through the pages. The kind names what is different from what was seen, separated by commas.
func (t *talker) firstRun(kind string) {
	is := func(what string) bool { return strings.Contains(","+kind+",", ","+what+",") }
	draw(colours)
	if press() != "\r" {
		t.note("wrong_key", nil)
	}
	switch {
	case is("known-account"):
		return
	case is("frozen"):
		draw(news)
		time.Sleep(time.Minute)
	case is("moving"):
		for i := 0; ; i++ {
			draw(fmt.Sprintf("%s %d", news, i))
			time.Sleep(100 * time.Millisecond)
		}
	}
	ticked, at := !is("empty"), 0
	for {
		t.ask(is, ticked, at)
		switch key := press(); {
		case key == "\r" && at == 0:
			if !is("stuck") {
				ticked = !ticked
			}
			t.note("toggled", nil)
		case key == "\r" && at == 1:
			t.note("went_back", nil)
			draw(colours)
			press()
			at = 0
		case key == "\r":
			t.note("sent", map[string]any{"ticked": ticked})
			if is("returns") {
				draw(news)
				time.Sleep(200 * time.Millisecond)
				ticked, at = true, 0
				continue
			}
			if is("another") {
				draw(news)
				time.Sleep(time.Minute)
			}
			return
		case key == "[B" && is("one-row"):
			at = 2
		case key == "[B" && at < 2:
			at++
		case key == "[C" && at == 1:
			at = 2
		case key == "[D" && at == 2:
			at = 1
		case key == "[A" && at > 0:
			at = 0
		}
	}
}

func (t *talker) ask(is func(string) bool, ticked bool, at int) {
	box := map[bool]string{true: "[x]", false: "[ ]"}
	if is("dash") {
		box[false] = "[-]"
	}
	if is("bare") {
		box[false] = ""
	}
	sign := func(on bool) string {
		if on {
			return ">"
		}
		return " "
	}
	button := func(name string, ink int, on bool) string {
		switch {
		case is("sign"):
			return sign(on) + " [" + name + "]"
		case is("plain"):
			return "  [" + name + "]"
		case is("bright") && on:
			return fmt.Sprintf("  \x1b[1;38;5;39m[%s]\x1b[0m", name)
		case is("bright"):
			return "  [" + name + "]"
		case on:
			return fmt.Sprintf("> \x1b[7;%dm %s \x1b[0m", ink, name)
		}
		return fmt.Sprintf("  \x1b[1;%dm[%s]\x1b[0m", ink, name)
	}
	page := fmt.Sprintf(question, sign(at == 0), box[ticked], button("Previous", 34, at == 1), button("Done", 32, at == 2),
		map[bool]string{true: "Toggle", false: "Confirm"}[at == 0])
	page = strings.Replace(page, "Terms of Service & Data Use", "\x1b[1mTerms of Service & Data Use\x1b[0m", 1)
	page = strings.Replace(page, "↑/↓ Navigate · enter ", "\x1b[1;94m↑/↓\x1b[0;90m Navigate · \x1b[1;94menter\x1b[0;90m ", 1) + "\x1b[0m"
	if is("reworded") {
		page = strings.Replace(page, "my Interactions data", "my Interactions data and voice", 1)
	}
	if is("shifts") && !ticked {
		page = strings.Replace(page, "Links:", "By continuing you agree to more.\nLinks:", 1)
	}
	draw(page)
}
