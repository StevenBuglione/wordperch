// Command prepare gives a reader's new volume to the agent's user (#175) and fills one from an archive the server
// wrote (#307). WordPerch's sandbox runs it under two names:
//
//	/bin/sh   in a PREPARE container, as root with only CHOWN, no network and the volume at /profile
//	/bin/tar  in an AGENT container, as the agent's user with no network, with the archive on standard input
//
// It is neither a shell nor tar: under each name it accepts exactly the one fixed command the server gives it, and
// refuses anything else. It is static, so its image is built FROM scratch and nothing is downloaded.
package main

import (
	"archive/tar"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"slices"
)

const (
	profile = "/profile"
	agent   = 1000
	// The only invocation the gate lets a PREPARE container make (PREPARE_COMMAND in crates/agents/src/sandbox.rs).
	command = "chmod 0700 /profile && chown 1000:1000 /profile"
	// Most an archive may unpack to.
	unpackLimit = 64 << 20
)

// UNPACK_ARGUMENTS in crates/agents/src/runtime/volumes.rs.
var unpackArguments = []string{"-x", "-f", "-", "-C", profile}

func run(args []string, chmod func(string, os.FileMode) error, chown func(string, int, int) error) error {
	if len(args) != 2 || args[0] != "-c" || args[1] != command {
		return fmt.Errorf("prepare runs only the fixed ownership step")
	}
	if err := chmod(profile, 0o700); err != nil {
		return err
	}
	return chown(profile, agent, agent)
}

func unpack(args []string, in io.Reader, to string) error {
	if !slices.Equal(args, unpackArguments) {
		return errors.New("prepare unpacks only into the profile")
	}
	root, err := os.OpenRoot(to)
	if err != nil {
		return err
	}
	defer root.Close()
	archive, left, placed := tar.NewReader(in), int64(unpackLimit), map[string]bool{}
	for {
		entry, err := archive.Next()
		if errors.Is(err, io.EOF) {
			return nil
		}
		if err != nil {
			return err
		}
		if !filepath.IsLocal(entry.Name) {
			return errors.New("the archive names a path outside the profile")
		}
		name := filepath.Clean(entry.Name)
		if placed[name] {
			return errors.New("the archive names a path twice")
		}
		placed[name] = true
		if left -= entry.Size; left < 0 {
			return errors.New("the archive is too large")
		}
		if err := place(root, entry, archive); err != nil {
			return err
		}
	}
}

func place(root *os.Root, entry *tar.Header, content io.Reader) error {
	mode := os.FileMode(entry.Mode).Perm()
	switch entry.Typeflag {
	case tar.TypeDir:
		if err := root.Mkdir(entry.Name, mode); err != nil && !errors.Is(err, os.ErrExist) {
			return err
		}
		return nil
	case tar.TypeReg:
		// A file from an earlier run is replaced, never followed or written into: a link there goes with it.
		if err := root.Remove(entry.Name); err != nil && !errors.Is(err, os.ErrNotExist) {
			return err
		}
		file, err := root.OpenFile(entry.Name, os.O_CREATE|os.O_EXCL|os.O_WRONLY, mode)
		if err != nil {
			return err
		}
		_, err = io.Copy(file, content)
		return errors.Join(err, file.Close())
	}
	return errors.New("the archive holds something other than files and folders")
}

func main() {
	var err error
	if filepath.Base(os.Args[0]) == "tar" {
		err = unpack(os.Args[1:], os.Stdin, profile)
	} else {
		err = run(os.Args[1:], os.Chmod, os.Chown)
	}
	if err != nil {
		fmt.Fprintln(os.Stderr, "prepare:", err)
		os.Exit(1)
	}
}
