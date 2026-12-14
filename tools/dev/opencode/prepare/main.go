// Command prepare gives a reader's new volume to the agent's user (#175). WordPerch's sandbox runs it as /bin/sh in
// a PREPARE container, as root with only CHOWN, no network and the volume at /profile. It is not a shell: it accepts
// exactly the one fixed command the sandbox's gate allows, and refuses anything else. It is static, so its image is
// built FROM scratch and nothing is downloaded.
package main

import (
	"fmt"
	"os"
)

// The only invocation the gate lets a PREPARE container make (Sandbox.PREPARE_ENTRYPOINT and PREPARE_COMMAND).
const command = "chmod 0700 /profile && chown 1000:1000 /profile"

const (
	profile = "/profile"
	agent   = 1000
)

func run(args []string, chmod func(string, os.FileMode) error, chown func(string, int, int) error) error {
	if len(args) != 2 || args[0] != "-c" || args[1] != command {
		return fmt.Errorf("prepare runs only the fixed ownership step")
	}
	if err := chmod(profile, 0o700); err != nil {
		return err
	}
	return chown(profile, agent, agent)
}

func main() {
	if err := run(os.Args[1:], os.Chmod, os.Chown); err != nil {
		fmt.Fprintln(os.Stderr, "prepare:", err)
		os.Exit(1)
	}
}
