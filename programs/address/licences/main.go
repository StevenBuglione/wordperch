// Writes the licence of every module inside a program into one text. It fails if a module comes without one, so a
// bundle can't be built that leaves a licence out.
//
//	go list -deps -json=ImportPath,Dir,Module,Standard . | go run ./licences >licences.txt
package main

import (
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
	"path/filepath"
	"runtime"
	"slices"
	"strings"
)

type pack struct {
	ImportPath string
	Dir        string
	Standard   bool
	Module     *struct {
		Path    string
		Version string
		Main    bool
	}
}

var kinds = []string{"LICENSE", "LICENCE", "COPYING", "COPYRIGHT", "NOTICE", "PATENTS"}

func main() {
	if err := write(os.Stdin, os.Stdout, runtime.GOROOT(), runtime.Version()); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

func write(packs io.Reader, out io.Writer, goroot, goversion string) error {
	texts := map[string]map[string]bool{}
	heading := "Go " + strings.TrimPrefix(goversion, "go")
	texts[heading] = map[string]bool{}
	take(texts[heading], goroot)
	for lines := json.NewDecoder(packs); ; {
		var one pack
		if err := lines.Decode(&one); errors.Is(err, io.EOF) {
			break
		} else if err != nil {
			return err
		}
		if one.Standard || one.Module == nil || one.Module.Main {
			continue
		}
		heading := one.Module.Path + " " + one.Module.Version
		if texts[heading] == nil {
			texts[heading] = map[string]bool{}
		}
		// A module can hold code under other licences in its folders, so each folder up to the module's own counts.
		inside := strings.TrimPrefix(one.ImportPath, one.Module.Path)
		root := strings.TrimSuffix(one.Dir, filepath.FromSlash(inside))
		for folder := one.Dir; len(folder) >= len(root); folder = filepath.Dir(folder) {
			take(texts[heading], folder)
		}
	}
	headings := make([]string, 0, len(texts))
	for heading, found := range texts {
		if len(found) == 0 {
			return fmt.Errorf("%s comes without a licence", heading)
		}
		headings = append(headings, heading)
	}
	slices.Sort(headings)
	fmt.Fprintln(out, "The program that makes WordPerch's secure address contains the work below. Thank you to everyone who wrote it.")
	for _, heading := range headings {
		fmt.Fprintf(out, "\n%s\n%s\n", strings.Repeat("=", 100), heading)
		all := make([]string, 0, len(texts[heading]))
		for text := range texts[heading] {
			all = append(all, text)
		}
		slices.Sort(all)
		for _, text := range all {
			fmt.Fprintf(out, "\n%s\n", strings.TrimSpace(text))
		}
	}
	return nil
}

func take(into map[string]bool, folder string) {
	entries, _ := os.ReadDir(folder)
	for _, entry := range entries {
		name := strings.ToUpper(entry.Name())
		isOne := slices.ContainsFunc(kinds, func(kind string) bool { return strings.HasPrefix(name, kind) })
		if !isOne || entry.IsDir() || strings.HasSuffix(name, ".GO") {
			continue
		}
		if text, err := os.ReadFile(filepath.Join(folder, entry.Name())); err == nil && strings.TrimSpace(string(text)) != "" {
			into[string(text)] = true
		}
	}
}
