package main

import (
	"archive/tar"
	"bytes"
	"errors"
	"os"
	"path/filepath"
	"testing"
)

func TestOnlyTheFixedStepRuns(t *testing.T) {
	var did []string
	chmod := func(path string, mode os.FileMode) error {
		did = append(did, "chmod "+path+" "+mode.String())
		return nil
	}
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

func archiveOf(t *testing.T, entries ...tar.Header) *bytes.Buffer {
	t.Helper()
	out := &bytes.Buffer{}
	archive := tar.NewWriter(out)
	for _, entry := range entries {
		content := bytes.Repeat([]byte("x"), int(entry.Size))
		if err := archive.WriteHeader(&entry); err != nil {
			t.Fatal(err)
		}
		if _, err := archive.Write(content); err != nil {
			t.Fatal(err)
		}
	}
	if err := archive.Close(); err != nil {
		t.Fatal(err)
	}
	return out
}

func TestOnlyFilesAndFoldersInsideTheProfileAreUnpacked(t *testing.T) {
	to := t.TempDir()
	good := archiveOf(t, tar.Header{Name: "folder/", Typeflag: tar.TypeDir, Mode: 0o700},
		tar.Header{Name: "folder/auth.json", Typeflag: tar.TypeReg, Mode: 0o600, Size: 3})
	if err := unpack(unpackArguments, good, to); err != nil {
		t.Fatal(err)
	}
	info, err := os.Stat(filepath.Join(to, "folder/auth.json"))
	if err != nil || info.Size() != 3 || info.Mode().Perm() != 0o600 {
		t.Fatalf("%v %v", info, err)
	}
	for name, entry := range map[string]tar.Header{
		"outside":   {Name: "../outside", Typeflag: tar.TypeReg, Mode: 0o600},
		"absolute":  {Name: "/outside", Typeflag: tar.TypeReg, Mode: 0o600},
		"link":      {Name: "link", Typeflag: tar.TypeSymlink, Linkname: "/etc/passwd"},
		"too large": {Name: "large", Typeflag: tar.TypeReg, Mode: 0o600, Size: unpackLimit + 1},
	} {
		if err := unpack(unpackArguments, archiveOf(t, entry), to); err == nil {
			t.Fatalf("%s was unpacked", name)
		}
	}
	outside := filepath.Join(t.TempDir(), "kept")
	if err := errors.Join(os.WriteFile(outside, []byte("kept"), 0o600), os.Remove(filepath.Join(to, "folder/auth.json")),
		os.Symlink(outside, filepath.Join(to, "folder/auth.json"))); err != nil {
		t.Fatal(err)
	}
	again := func() *tar.Header {
		return &tar.Header{Name: "folder/auth.json", Typeflag: tar.TypeReg, Mode: 0o600, Size: 3}
	}
	if err := unpack(unpackArguments, archiveOf(t, *again()), to); err != nil {
		t.Fatal(err)
	}
	info, err = os.Lstat(filepath.Join(to, "folder/auth.json"))
	kept, _ := os.ReadFile(outside)
	if err != nil || !info.Mode().IsRegular() || string(kept) != "kept" {
		t.Fatalf("the earlier file was followed: %v %v %q", info, err, kept)
	}
	if err := unpack(unpackArguments, archiveOf(t, *again(), *again()), to); err == nil {
		t.Fatal("a path was unpacked twice")
	}
	for _, args := range [][]string{nil, {"-x"}, {"-c", "-f", "-", "-C", profile}, {"-x", "-f", "-", "-C", "/"}} {
		if err := unpack(args, archiveOf(t), to); err == nil {
			t.Fatalf("%q ran", args)
		}
	}
}
