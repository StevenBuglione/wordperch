package main

import (
	"encoding/json"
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
	text, err := os.ReadFile("../../../../plugins/harnesses/antigravity/plugin.json")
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
	for _, kind := range []string{"", "sign", "one-row", "dash", "empty", "empty,sign,dash", "one-row,sign"} {
		for _, answer := range []bool{false, true} {
			c := dial(t, "first-run:"+kind, asked(t, &answer))
			c.until("the answer", is("answered"))
			c.begin()
			if got := c.sent(); !slices.Equal(got, []any{answer}) {
				t.Errorf("%q, %t: sent %v", kind, answer, got)
			}
			if len(c.logged("went_back"))+len(c.logged("wrong_key")) != 0 {
				t.Errorf("%q, %t: a wrong key", kind, answer)
			}
		}
	}
}

func TestAPageThatIsNotAsExpectedIsNeverSent(t *testing.T) {
	no := false
	for kind, check := range map[string]string{"reworded": checkWording, "stuck": checkMark, "bare": checkMark,
		"shifts": checkRest, "plain": checkFocus} {
		c := dial(t, "first-run:"+kind, asked(t, &no))
		began := time.Now()
		got := c.until("a failure", is("failed"))
		if got.Why != whyChanged || got.Line != "terms: "+check {
			t.Errorf("%s: %q %q", kind, got.Why, got.Line)
		}
		if time.Since(began) > 6*time.Second {
			t.Errorf("%s: took %v", kind, time.Since(began))
		}
		if sent := c.sent(); len(sent) != 0 {
			t.Errorf("%s: sent %v", kind, sent)
		}
	}
}

func TestWithoutAnAnswerTheQuestionIsLeftAlone(t *testing.T) {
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
	for kind, after := range map[string]string{"frozen": "colors", "moving": "colors", "another": "terms"} {
		c := dial(t, "first-run:"+kind, asked(t, &no))
		if got := c.until("a failure", is("failed")); got.Why != whyPage || got.Line != after {
			t.Errorf("%s: %q after %q", kind, got.Why, got.Line)
		}
		for _, e := range c.all {
			if strings.Contains(e.Line, "Ada") {
				t.Errorf("%s: what was on the screen left the container", kind)
			}
		}
	}
	c := dial(t, "first-run:returns", asked(t, &no))
	if got := c.until("a failure", is("failed")); got.Why != whyChanged || got.Line != "terms: "+checkAgain {
		t.Errorf("a page that comes back: %q %q", got.Why, got.Line)
	}
}

func TestAnAccountThatAlreadyAnsweredIsNotAskedAgain(t *testing.T) {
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
