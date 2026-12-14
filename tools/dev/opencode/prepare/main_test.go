package main

import (
	"errors"
	"os"
	"testing"
)

func TestOnlyTheFixedStepRuns(t *testing.T) {
	var did []string
	chmod := func(path string, mode os.FileMode) error { did = append(did, "chmod "+path+" "+mode.String()); return nil }
	chown := func(path string, uid, gid int) error {
		if uid != 1000 || gid != 1000 {
			return errors.New("wrong owner")
		}
		did = append(did, "chown "+path)
		return nil
	}
	if err := run([]string{"-c", command}, chmod, chown); err != nil {
		t.Fatal(err)
	}
	if len(did) != 2 || did[0] != "chmod /profile -rwx------" || did[1] != "chown /profile" {
		t.Fatalf("did %v", did)
	}
	for _, args := range [][]string{nil, {"-c"}, {"-c", "id"}, {"-c", command + "; id"}, {command}, {"-c", command, "x"}} {
		did = nil
		if err := run(args, chmod, chown); err == nil || len(did) != 0 {
			t.Fatalf("%q ran: %v", args, did)
		}
	}
	// A failed chmod stops before the owner changes.
	did = nil
	if err := run([]string{"-c", command}, func(string, os.FileMode) error { return errors.New("read-only") }, chown); err == nil || len(did) != 0 {
		t.Fatalf("continued after a failure: %v", did)
	}
}
