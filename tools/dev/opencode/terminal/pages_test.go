package main

import (
	"encoding/json"
	"fmt"
	"os"
	"slices"
	"strings"
	"testing"
	"time"
)

func shown(s *Screen) string {
	view := s.View()
	return view.Text()
}

// asked is the description with the pages of the plugin's own manifest, so the words are tested where they are kept.
func asked(t *testing.T, answer *bool) Description {
	t.Helper()
	text, err := os.ReadFile("../../../../plugins/contract-fixtures/wordperch-antigravity.json")
	if err != nil {
		t.Fatal(err)
	}
	var manifest struct {
		Harness struct {
			Terminal struct {
				Pages []Page `json:"pages"`
			} `json:"terminal"`
		} `json:"harness"`
	}
	if err := json.Unmarshal(text, &manifest); err != nil || len(manifest.Harness.Terminal.Pages) != 2 {
		t.Fatalf("the manifest's pages: %v", err)
	}
	d := description()
	d.Pages, d.Answer = manifest.Harness.Terminal.Pages, answer
	return d
}

func (c *call) sent() []any {
	all := []any{}
	for _, one := range c.logged("sent") {
		all = append(all, one["ticked"])
	}
	return all
}

func TestTheReadersOwnAnswerIsGivenHoweverThePageShowsIt(t *testing.T) {
	t.Parallel()
	for _, kind := range []string{"", "sign", "bright", "one-row", "dash", "empty", "empty,sign,dash", "one-row,sign"} {
		for _, answer := range []bool{false, true} {
			t.Run(fmt.Sprintf("%s:%t", kind, answer), func(t *testing.T) {
				t.Parallel()
				c := dialWith(t, hasty, "first-run:"+kind, asked(t, &answer))
				c.until("the answer", is("answered"))
				c.begin()
				if got := c.sent(); !slices.Equal(got, []any{answer}) {
					t.Errorf("sent %v", got)
				}
				if len(c.logged("went_back"))+len(c.logged("wrong_key")) != 0 {
					t.Error("a wrong key")
				}
			})
		}
	}
}

func TestAPageThatIsNotAsExpectedIsNeverSent(t *testing.T) {
	no := false
	t.Parallel()
	for kind, check := range map[string]string{"reworded": checkWording, "stuck": checkMark, "bare": checkMark,
		"shifts": checkRest, "plain": checkFocus} {
		t.Run(kind, func(t *testing.T) {
			t.Parallel()
			c := dialWith(t, hasty, "first-run:"+kind, asked(t, &no))
			if got := c.until("a failure", is("failed")); got.Why != whyChanged || got.Line != "terms: "+check {
				t.Errorf("%q %q", got.Why, got.Line)
			}
			if sent := c.sent(); len(sent) != 0 {
				t.Errorf("sent %v", sent)
			}
		})
	}
}

func TestAFocusNobodyCanSeeIsDescribedByNamesAlone(t *testing.T) {
	t.Parallel()
	no := false
	c := dialWith(t, hasty, "first-run:plain", asked(t, &no))
	c.until("a failure", is("failed"))
	looks := []string{}
	for _, e := range c.all {
		if e.Event == "looked" {
			looks = append(looks, e.Line)
		}
	}
	if want := []string{"down: nothing", "right: nothing", "down: nothing"}; !slices.Equal(looks, want) {
		t.Errorf("%q", looks)
	}
	focused, first := &Screen{}, &Screen{}
	first.Write([]byte("> [ ] agree\r\n  \x1b[1;34m[Previous]\x1b[0m   \x1b[1;32m[Done]\x1b[0m"))
	focused.Write([]byte("  [ ] agree\r\n> \x1b[7;34m Previous \x1b[0m   \x1b[1;32m[Done]\x1b[0m"))
	before, now := first.View(), focused.View()
	for button, want := range map[string]string{"Done": "other-changed other-signed", "[Done]": "other-gone"} {
		b := &Box{Text: "agree", Focus: ">", Button: button, Others: []string{strings.Replace(button, "Done", "Previous", 1)}}
		if got := now.looks(b, &before); got != want {
			t.Errorf("%s: %q", button, got)
		}
	}
}

func TestWithoutAnAnswerTheQuestionIsLeftAlone(t *testing.T) {
	t.Parallel()
	c := dial(t, "first-run:", asked(t, nil))
	if got := c.until("a failure", is("failed")); got.Why != whyQuestion {
		t.Fatalf("failed for %q", got.Why)
	}
	c.send(Order{Do: "press", Key: "start"})
	time.Sleep(300 * time.Millisecond)
	if len(c.sent())+len(c.logged("toggled")) != 0 {
		t.Fatal("a key was pressed on the question")
	}
}

func TestAnUnknownPageEndsTheStartAndNamesNothingItSaw(t *testing.T) {
	no := false
	t.Parallel()
	for kind, after := range map[string]string{"frozen": "colors", "moving": "colors", "another": "terms"} {
		t.Run(kind, func(t *testing.T) {
			t.Parallel()
			c := dialWith(t, hasty, "first-run:"+kind, asked(t, &no))
			if got := c.until("a failure", is("failed")); got.Why != whyPage || got.Line != after {
				t.Errorf("%q after %q", got.Why, got.Line)
			}
			for _, e := range c.all {
				if strings.Contains(e.Line, "Ada") {
					t.Error("what was on the screen left the container")
				}
			}
		})
	}
	t.Run("returns", func(t *testing.T) {
		t.Parallel()
		c := dialWith(t, hasty, "first-run:returns", asked(t, &no))
		if got := c.until("a failure", is("failed")); got.Why != whyChanged || got.Line != "terms: "+checkAgain {
			t.Errorf("%q %q", got.Why, got.Line)
		}
	})
}

func TestAnAccountThatAlreadyAnsweredIsNotAskedAgain(t *testing.T) {
	t.Parallel()
	no := false
	c := dial(t, "first-run:known-account", asked(t, &no))
	c.begin()
	if slices.ContainsFunc(c.all, is("answered")) {
		t.Fatal("an answer was reported that nobody gave")
	}
}

func TestADescriptionCanOnlyNameKnownKeys(t *testing.T) {
	d := asked(t, nil)
	for _, spoil := range []func(*Page){
		func(p *Page) { p.Press = "delete" }, func(p *Page) { p.Box.Moves = []string{"/quit"} },
		func(p *Page) { p.Shows = nil }, func(p *Page) { p.Box.Ticked = "" },
	} {
		one := d
		one.Pages = slices.Clone(d.Pages)
		box := *one.Pages[1].Box
		one.Pages[1].Box = &box
		spoil(&one.Pages[1])
		text, _ := json.Marshal(one)
		if _, err := describe(string(text)); err == nil {
			t.Errorf("%s", text)
		}
	}
}

func TestTheScreenKnowsHowWordsLook(t *testing.T) {
	s := &Screen{}
	s.Write([]byte("\x1b[1;38;5;39mone\x1b[0m two \x1b[38:2::1:2:3;7mthree\x1b[m one\r\n four"))
	view := s.View()
	if _, _, found := view.find("one"); found {
		t.Error("words that are there twice have no one place")
	}
	look := func(words string) Look {
		looks, found := view.style(words)
		if !found {
			t.Fatalf("%q is not there", words)
		}
		return looks[0]
	}
	if look("two") != (Look{}) || look("three") != (Look{reversed: true, ink: "2::1:2:3"}) || view[0][0].look != (Look{bold: true, ink: "5:39"}) {
		t.Errorf("%+v %+v %+v", look("two"), look("three"), view[0][0].look)
	}
}
