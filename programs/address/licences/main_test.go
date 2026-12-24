package main

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
)

func TestEveryModuleBringsItsLicence(t *testing.T) {
	folder := t.TempDir()
	put := func(name, text string) {
		path := filepath.Join(folder, name)
		os.MkdirAll(filepath.Dir(path), 0o700)
		os.WriteFile(path, []byte(text), 0o600)
	}
	put("go/LICENSE", "the language")
	put("a/LICENSE", "of a")
	put("a/inner/deep/LICENSE.txt", "of a's inner part")
	put("a/license.go", "package a")
	put("b/code.go", "package b")
	pack := func(module, path string) string {
		line, _ := json.Marshal(map[string]any{
			"ImportPath": "example.com/" + path, "Dir": filepath.Join(folder, path),
			"Module": map[string]any{"Path": "example.com/" + module, "Version": "v1.0.0"},
		})
		return string(line)
	}
	var out strings.Builder
	if err := write(strings.NewReader(pack("a", "a/inner/deep")), &out, filepath.Join(folder, "go"), "go1"); err != nil {
		t.Fatal(err)
	}
	for _, text := range []string{"Go 1\n", "the language", "example.com/a v1.0.0", "of a\n", "of a's inner part"} {
		if !strings.Contains(out.String(), text) {
			t.Errorf("%q is missing from %s", text, out.String())
		}
	}
	if strings.Contains(out.String(), "package a") {
		t.Error("code was taken for a licence")
	}
	err := write(strings.NewReader(pack("a", "a")+pack("b", "b")), &out, filepath.Join(folder, "go"), "go1")
	if err == nil || !strings.Contains(err.Error(), "example.com/b v1.0.0") {
		t.Errorf("a missing licence was let through: %v", err)
	}
}
