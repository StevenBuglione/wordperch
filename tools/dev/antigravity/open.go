// Single-use xdg-open for the isolated Antigravity login. Only the public browser navigation crosses the boundary.
package main

import (
	"net/url"
	"os"
)

func main() {
	if len(os.Args) != 2 {
		os.Exit(1)
	}
	u, err := url.Parse(os.Args[1])
	if err != nil || u.Scheme != "https" || u.Host != "accounts.google.com" || u.Path != "/o/oauth2/auth" || u.User != nil {
		os.Exit(1)
	}
	f, err := os.OpenFile("/open/request", os.O_CREATE|os.O_EXCL|os.O_WRONLY, 0600)
	if err != nil {
		os.Exit(1)
	}
	f.WriteString(u.String())
	f.Close()
}
