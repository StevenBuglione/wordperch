package main

import (
	"fmt"
	"io"
	"net/http"
	"strings"
	"testing"
	"time"
)

// At a dollar for a thousand tokens, 100 tokens of output and about 200 bytes of request, a completion can cost $0.30.
const priced = `{"provider":{"max_price":{"prompt":1000,"completion":1000}},"max_tokens":100}`

func spending(t *testing.T, request, answer string, upstream http.HandlerFunc) (func(padding int) int, func() float64) {
	t.Helper()
	rl, handler, log := relayWith(t, upstream)
	pinned, err := parsePinned(priced)
	if err != nil {
		t.Fatal(err)
	}
	if handler.budget, err = parseBudget(request, answer, pinned); err != nil {
		t.Fatal(err)
	}
	handler.pinned = pinned
	ask := func(padding int) int {
		body := `{"model":"meta/muse-ember-1.1:free","messages":[{"role":"user","content":"` + strings.Repeat("a", padding) + `"}]}`
		resp, err := http.Post(rl.URL+"/api/v1/chat/completions", "application/json", strings.NewReader(body))
		if err != nil {
			t.Fatal(err)
		}
		io.Copy(io.Discard, resp.Body)
		resp.Body.Close()
		if resp.StatusCode == http.StatusForbidden &&
			find(log, func(m map[string]any) bool { return m["decision"] == "deny" && m["reason"] == "limit" }, time.Second) == nil {
			t.Fatal("the refusal isn't in the log")
		}
		return resp.StatusCode
	}
	return ask, func() float64 {
		handler.budget.mu.Lock()
		defer handler.budget.mu.Unlock()
		return handler.budget.spent
	}
}

func costing(cost string, sent *int) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		if r.Method != http.MethodPost {
			http.NotFound(w, r)
			return
		}
		*sent++
		w.Header().Set("Content-Type", "text/event-stream")
		fmt.Fprintf(w, "data: {\"id\":\"gen-%d\",\"choices\":[{\"finish_reason\":\"stop\"}]}\n\n", *sent)
		if cost != "" {
			fmt.Fprintf(w, "data: {\"choices\":[],\"usage\":{\"prompt_tokens\":1,\"completion_tokens\":1,\"cost\":%s}}\n\n", cost)
		}
		io.WriteString(w, "data: [DONE]\n\n")
	}
}

func near(a, b float64) bool { return a-b < 1e-9 && b-a < 1e-9 }

func TestStepsMayCostMoreTogetherThanOneRequestMay(t *testing.T) {
	sent := 0
	ask, spent := spending(t, "0.4", "1", costing("0.15", &sent))
	for step := 1; step <= 4; step++ {
		if status := ask(0); status != 200 {
			t.Fatalf("step %d: %d", step, status)
		}
	}
	if !near(spent(), 0.6) {
		t.Fatalf("four steps at $0.15 count as %v", spent())
	}
}

func TestAStepThatCouldPassTheAnswersLimitIsNeverSent(t *testing.T) {
	sent := 0
	ask, spent := spending(t, "0.5", "0.6", costing("0.2", &sent))
	if a, b, c := ask(0), ask(0), ask(0); a != 200 || b != 200 || c != 403 {
		t.Fatalf("got %d %d %d", a, b, c)
	}
	if sent != 2 || !near(spent(), 0.4) {
		t.Fatalf("%d sent, %v spent", sent, spent())
	}
}

func TestOneRequestThatCouldCostTooMuchIsNeverSent(t *testing.T) {
	sent := 0
	ask, spent := spending(t, "0.5", "100", costing("0.01", &sent))
	if small, large := ask(0), ask(1000); small != 200 || large != 403 || sent != 1 {
		t.Fatalf("got %d %d, %d sent", small, large, sent)
	}
	if !near(spent(), 0.01) {
		t.Fatalf("%v spent", spent())
	}
}

func TestACompletionThatDoesNotSayItsCostCountsAtItsMost(t *testing.T) {
	sent := 0
	ask, spent := spending(t, "0.5", "0.5", costing("", &sent))
	if a, b := ask(0), ask(0); a != 200 || b != 403 || spent() < 0.1 {
		t.Fatalf("got %d %d, %v spent", a, b, spent())
	}
}

func TestACompletionOpenRouterRefusedCostsNothing(t *testing.T) {
	ask, spent := spending(t, "0.5", "0.5", func(w http.ResponseWriter, r *http.Request) {
		w.WriteHeader(http.StatusTooManyRequests)
		io.WriteString(w, `{"error":{"code":429}}`)
	})
	if a, b := ask(0), ask(0); a != 429 || b != 429 || !near(spent(), 0) {
		t.Fatalf("got %d %d, %v spent", a, b, spent())
	}
}

func TestAFreeModelRunsWithNothingToSpend(t *testing.T) {
	free, _ := parsePinned(`{"provider":{"max_price":{"prompt":0,"completion":0}},"max_tokens":600}`)
	b, err := parseBudget("0", "0", free)
	if err != nil {
		t.Fatal(err)
	}
	if _, ok := b.reserve(1 << 20); !ok {
		t.Fatal("a free completion was refused")
	}
}

func TestLimitsNeedAmountsAndPrices(t *testing.T) {
	pinned, _ := parsePinned(priced)
	if b, err := parseBudget("", "", nil); b != nil || err != nil {
		t.Fatalf("no limits: %v %v", b, err)
	}
	for _, pair := range [][2]string{{"", "1"}, {"1", ""}, {"-1", "1"}, {"1", "NaN"}, {"x", "1"}, {"1", "Inf"}} {
		if _, err := parseBudget(pair[0], pair[1], pinned); err == nil {
			t.Errorf("%v was accepted", pair)
		}
	}
	for _, body := range []string{`{}`, `{"max_tokens":5}`, `{"provider":{"max_price":{"prompt":1,"completion":1}}}`,
		`{"provider":{"max_price":{"prompt":-1,"completion":1}},"max_tokens":5}`} {
		without, _ := parsePinned(body)
		if _, err := parseBudget("1", "1", without); err == nil {
			t.Errorf("limits with -body %s were accepted", body)
		}
	}
}
