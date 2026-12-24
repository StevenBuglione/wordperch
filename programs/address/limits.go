package main

import (
	"net/http"
	"strings"
)

// oneRefusal ends the certificate library's own retrying when the certificate authority says it has had too many
// requests. Asking on every ten seconds would only prolong the limit, and the person would never hear the reason.
type oneRefusal struct{ next http.RoundTripper }

func (o oneRefusal) RoundTrip(asks *http.Request) (*http.Response, error) {
	answer, err := o.next.RoundTrip(asks)
	if err == nil && answer.StatusCode == http.StatusTooManyRequests &&
		strings.HasPrefix(answer.Header.Get("Content-Type"), "application/problem+json") {
		answer.StatusCode = http.StatusForbidden
	}
	return answer, err
}
