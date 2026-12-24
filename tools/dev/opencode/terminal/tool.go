package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"net"
	"os"
	"strings"
	"time"
)

// Answer is what a tool is told before its sound starts.
type Answer struct {
	Accepted bool   `json:"accepted"`
	Prints   string `json:"prints,omitempty"`
	Why      string `json:"why,omitempty"`
}

// tool is this command under the name of parec, paplay or sh. It holds nothing itself: it hands its arguments and its
// streams to the first process and ends when that side does.
func tool(socket, name string, arguments []string) int {
	if g, asks := guarded(name, arguments); asks {
		fmt.Println(ask(socket, name, arguments, g))
		return 0
	}
	connection, err := net.Dial("unix", socket)
	if err != nil {
		fmt.Fprintln(os.Stderr, name+": connection refused")
		return 1
	}
	defer connection.Close()
	line, _ := json.Marshal(Greeting{Tool: name, Arguments: arguments})
	if _, err := connection.Write(append(line, '\n')); err != nil {
		return 1
	}
	in := bufio.NewReader(connection)
	text, err := in.ReadBytes('\n')
	var answer Answer
	if err != nil || json.Unmarshal(text, &answer) != nil {
		return 1
	}
	if !answer.Accepted {
		fmt.Fprintln(os.Stderr, name+": "+answer.Why)
		return 126
	}
	if answer.Prints != "" {
		fmt.Print(answer.Prints)
		return 0
	}
	go func() {
		from := io.Reader(os.Stdin)
		if file := lastFile(name, arguments); file != "" {
			opened, err := os.Open(file)
			if err != nil {
				fmt.Fprintln(os.Stderr, name+": "+err.Error())
				os.Exit(1)
			}
			from = opened
		}
		io.Copy(connection, from)
		connection.(*net.UnixConn).CloseWrite()
	}()
	if _, err := io.Copy(os.Stdout, in); err != nil {
		return 1
	}
	return 0
}

// ask passes a hook on. Whatever goes wrong on the way, the answer is no.
func ask(socket, name string, arguments []string, g Guard) string {
	connection, err := net.DialTimeout("unix", socket, mostGuarding)
	if err != nil {
		return g.refusal()
	}
	defer connection.Close()
	connection.SetDeadline(time.Now().Add(mostGuarding))
	line, _ := json.Marshal(Greeting{Tool: name, Arguments: arguments})
	connection.Write(append(line, '\n'))
	in := bufio.NewReader(connection)
	var accepted Answer
	if text, err := in.ReadBytes('\n'); err != nil || json.Unmarshal(text, &accepted) != nil || !accepted.Accepted {
		return g.refusal()
	}
	go func() {
		io.Copy(connection, os.Stdin)
		connection.(*net.UnixConn).CloseWrite()
	}()
	answer, err := in.ReadString('\n')
	if err != nil {
		return g.refusal()
	}
	return strings.TrimSpace(answer)
}

// lastFile is the sound file paplay was asked to play, if it wasn't standard input.
func lastFile(name string, arguments []string) string {
	if !strings.Contains(name, "play") {
		return ""
	}
	request, err := understand(arguments, true)
	if err != nil {
		return ""
	}
	return request.File
}
