// Command claudelaunch runs Claude in WordPerch's sandbox with the reader's sign-in read-only (#175). It ships in
// Claude's image at /opt/claude/launch, beside the unmodified program, and has two modes:
//
//	launch run [claude arguments...]
//
// The reader's volume is mounted read-only at /profile. The launcher copies it to a per-run folder in the container's
// own temporary space, runs Claude there, and when Claude has ended reports a changed sign-in file to the server on
// standard error, in one line marked with the run's nonce. The copy goes with the container. The launcher never
// prints the file anywhere else.
//
//	launch store <sha256 the run started from>
//
// The server's write-back, with the volume mounted writable and nothing else running: the new sign-in file arrives on
// standard input and replaces the old one atomically, only if the old one is still the one the run started from.
// Exit code 3 means another run got there first, and nothing was written.
package main

import (
	"crypto/sha256"
	"encoding/base64"
	"encoding/hex"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"io/fs"
	"os"
	"os/exec"
	"os/signal"
	"path/filepath"
	"regexp"
	"syscall"
)

// Fixed in the image; only this program's own tests change them.
var (
	profile = "/profile"
	claude  = "/opt/claude/claude"
)

const (
	credentials = ".credentials.json"
	account     = ".claude.json"
	nonceName   = "WORDPERCH_RESULT_NONCE"
	// Most a profile copy may hold, and most a sign-in file may be.
	copyLimit = 64 << 20
	fileLimit = 64 << 10
	conflict  = 3
)

var nonceFormat = regexp.MustCompile(`^[0-9a-f]{32,64}$`)

func digest(path string) (string, error) {
	data, err := os.ReadFile(path)
	if errors.Is(err, fs.ErrNotExist) {
		return "", nil
	}
	if err != nil {
		return "", err
	}
	sum := sha256.Sum256(data)
	return hex.EncodeToString(sum[:]), nil
}

// The account a profile belongs to, as Claude records it, or "" when it records none.
func accountOf(dir string) string {
	data, err := os.ReadFile(filepath.Join(dir, account))
	if err != nil || len(data) > copyLimit {
		return ""
	}
	var state struct {
		OauthAccount struct {
			AccountUUID string `json:"accountUuid"`
		} `json:"oauthAccount"`
	}
	if json.Unmarshal(data, &state) != nil {
		return ""
	}
	return state.OauthAccount.AccountUUID
}

// Copies the profile's folders and regular files, owner-only. Links and anything else are left out.
func copyTree(from, to string) error {
	total := int64(0)
	return filepath.WalkDir(from, func(path string, entry fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		rel, err := filepath.Rel(from, path)
		if err != nil {
			return err
		}
		target := filepath.Join(to, rel)
		switch {
		case entry.IsDir():
			return os.MkdirAll(target, 0o700)
		case entry.Type().IsRegular():
			info, err := entry.Info()
			if err != nil {
				return err
			}
			if total += info.Size(); total > copyLimit {
				return errors.New("the profile is too large to copy")
			}
			data, err := os.ReadFile(path)
			if err != nil {
				return err
			}
			return os.WriteFile(target, data, 0o600)
		}
		return nil
	})
}

type result struct {
	From        string `json:"from"`
	Credentials string `json:"credentials"`
	Account     string `json:"account"`
	CopyAccount string `json:"copyAccount"`
}

func run(args []string) int {
	nonce := os.Getenv(nonceName)
	if !nonceFormat.MatchString(nonce) {
		fmt.Fprintln(os.Stderr, "launch: no run nonce")
		return 1
	}
	temporary := os.Getenv("TMPDIR")
	if temporary == "" {
		temporary = "/tmp"
	}
	copied := filepath.Join(temporary, "profile")
	if err := os.MkdirAll(copied, 0o700); err != nil {
		fmt.Fprintln(os.Stderr, "launch: could not make the profile copy")
		return 1
	}
	if err := copyTree(profile, copied); err != nil {
		fmt.Fprintln(os.Stderr, "launch: could not copy the profile")
		return 1
	}
	from, err := digest(filepath.Join(profile, credentials))
	if err != nil {
		fmt.Fprintln(os.Stderr, "launch: could not read the sign-in")
		return 1
	}
	owner := accountOf(profile)

	// Claude sees the copy as its profile, and never the nonce.
	env := []string{}
	for _, entry := range os.Environ() {
		if len(entry) >= len(nonceName)+1 && entry[:len(nonceName)+1] == nonceName+"=" {
			continue
		}
		if len(entry) >= 18 && entry[:18] == "CLAUDE_CONFIG_DIR=" {
			continue
		}
		env = append(env, entry)
	}
	env = append(env, "CLAUDE_CONFIG_DIR="+copied)
	program := exec.Command(claude, args...)
	program.Env = env
	program.Stdin, program.Stdout, program.Stderr = os.Stdin, os.Stdout, os.Stderr
	if err := program.Start(); err != nil {
		fmt.Fprintln(os.Stderr, "launch: Claude did not start")
		return 1
	}
	signals := make(chan os.Signal, 2)
	signal.Notify(signals, syscall.SIGTERM, syscall.SIGINT)
	go func() {
		for s := range signals {
			_ = program.Process.Signal(s)
		}
	}()
	code := 0
	if err := program.Wait(); err != nil {
		var exit *exec.ExitError
		if !errors.As(err, &exit) {
			return 1
		}
		code = exit.ExitCode()
		if code < 0 {
			code = 128 + int(exit.Sys().(syscall.WaitStatus).Signal())
		}
	}
	// Only a changed sign-in is reported, and only one Claude could have read: never a new sign-in from nothing.
	now, err := digest(filepath.Join(copied, credentials))
	if err == nil && from != "" && now != "" && now != from {
		data, err := os.ReadFile(filepath.Join(copied, credentials))
		if err == nil && len(data) <= fileLimit {
			line, _ := json.Marshal(result{from, string(data), owner, accountOf(copied)})
			fmt.Fprintf(os.Stderr, "\nwordperch-result %s %s\n", nonce, base64.StdEncoding.EncodeToString(line))
		}
	}
	return code
}

func store(expected string) int {
	data, err := io.ReadAll(io.LimitReader(os.Stdin, fileLimit+1))
	if err != nil || len(data) == 0 || len(data) > fileLimit {
		fmt.Fprintln(os.Stderr, "store: no sign-in to write")
		return 1
	}
	lock, err := os.OpenFile(filepath.Join(profile, ".wordperch.lock"), os.O_CREATE|os.O_RDWR, 0o600)
	if err != nil {
		fmt.Fprintln(os.Stderr, "store: the profile is not writable")
		return 1
	}
	defer lock.Close()
	if err := syscall.Flock(int(lock.Fd()), syscall.LOCK_EX); err != nil {
		return 1
	}
	current, err := digest(filepath.Join(profile, credentials))
	if err != nil {
		return 1
	}
	if current != expected {
		return conflict
	}
	partial := filepath.Join(profile, ".credentials.json.wordperch")
	file, err := os.OpenFile(partial, os.O_CREATE|os.O_TRUNC|os.O_WRONLY, 0o600)
	if err != nil {
		return 1
	}
	if _, err := file.Write(data); err != nil {
		file.Close()
		os.Remove(partial)
		return 1
	}
	if err := file.Sync(); err != nil || file.Close() != nil {
		os.Remove(partial)
		return 1
	}
	if err := os.Rename(partial, filepath.Join(profile, credentials)); err != nil {
		os.Remove(partial)
		return 1
	}
	if dir, err := os.Open(profile); err == nil {
		_ = dir.Sync()
		dir.Close()
	}
	return 0
}

func main() {
	if len(os.Args) >= 2 && os.Args[1] == "run" {
		os.Exit(run(os.Args[2:]))
	}
	if len(os.Args) == 3 && os.Args[1] == "store" && regexp.MustCompile(`^[0-9a-f]{64}$`).MatchString(os.Args[2]) {
		os.Exit(store(os.Args[2]))
	}
	fmt.Fprintln(os.Stderr, "launch: run or store only")
	os.Exit(2)
}
