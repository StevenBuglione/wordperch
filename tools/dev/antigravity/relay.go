// Starts the Antigravity CLI inside a sandbox that has no network of its own.
//
//	relay <proxy-port> -- <cli> [args...]
//
// The CLI's HTTPS_PROXY points at 127.0.0.1:<proxy-port> in the sandbox. Each connection there is
// passed to /net/proxy.sock, where the host proxy admits only Google endpoints. During sign-in the
// host passes the browser's return through /net/callback.sock to the CLI's own loopback listener,
// whose port is read from the authorization request the CLI wrote to /open/request. WORDPERCH_LAB_TOOLS names a loopback
// port that reaches the lab's pretend WordPerch tools at /net/tools.sock.
package main

import (
	"io"
	"net"
	"net/url"
	"os"
	"os/exec"
	"os/signal"
	"strconv"
	"syscall"
	"time"
)

func main() {
	if len(os.Args) < 4 || os.Args[2] != "--" {
		os.Exit(2)
	}
	port, err := strconv.Atoi(os.Args[1])
	if err != nil || port < 1024 || port > 65535 {
		os.Exit(2)
	}
	proxy, err := net.Listen("tcp", net.JoinHostPort("127.0.0.1", strconv.Itoa(port)))
	if err != nil {
		os.Exit(3)
	}
	go serve(proxy, func() (net.Conn, error) { return net.Dial("unix", "/net/proxy.sock") })
	if callback, err := net.Listen("unix", "/net/callback.sock"); err == nil {
		go serve(callback, dialCallback)
	}
	if tools := os.Getenv("WORDPERCH_LAB_TOOLS"); tools != "" {
		listener, err := net.Listen("tcp", net.JoinHostPort("127.0.0.1", tools))
		if err != nil {
			os.Exit(3)
		}
		go serve(listener, func() (net.Conn, error) { return net.Dial("unix", "/net/tools.sock") })
	}
	cmd := exec.Command(os.Args[3], os.Args[4:]...)
	cmd.Stdin, cmd.Stdout, cmd.Stderr = os.Stdin, os.Stdout, os.Stderr
	if err := cmd.Start(); err != nil {
		os.Exit(4)
	}
	signals := make(chan os.Signal, 2)
	signal.Notify(signals, syscall.SIGINT, syscall.SIGTERM, syscall.SIGHUP)
	go func() {
		for s := range signals {
			cmd.Process.Signal(s)
		}
	}()
	err = cmd.Wait()
	if exit, ok := err.(*exec.ExitError); ok {
		os.Exit(exit.ExitCode())
	}
	if err != nil {
		os.Exit(5)
	}
}

// dialCallback reaches the CLI's sign-in listener. Only a localhost redirect is accepted.
func dialCallback() (net.Conn, error) {
	raw, err := os.ReadFile("/open/request")
	if err != nil {
		return nil, err
	}
	request, err := url.Parse(string(raw))
	if err != nil {
		return nil, err
	}
	redirect, err := url.Parse(request.Query().Get("redirect_uri"))
	if err != nil || redirect.Scheme != "http" || redirect.Hostname() != "localhost" || redirect.Port() == "" {
		return nil, os.ErrInvalid
	}
	for _, host := range []string{"127.0.0.1", "::1"} {
		if c, err := net.DialTimeout("tcp", net.JoinHostPort(host, redirect.Port()), 3*time.Second); err == nil {
			return c, nil
		}
	}
	return nil, os.ErrNotExist
}

func serve(listener net.Listener, dial func() (net.Conn, error)) {
	for {
		client, err := listener.Accept()
		if err != nil {
			return
		}
		go func() {
			defer client.Close()
			upstream, err := dial()
			if err != nil {
				return
			}
			defer upstream.Close()
			done := make(chan struct{})
			go func() {
				io.Copy(upstream, client)
				if half, ok := upstream.(interface{ CloseWrite() error }); ok {
					half.CloseWrite()
				}
				close(done)
			}()
			io.Copy(client, upstream)
			<-done
		}()
	}
}
