package metric

import (
	"errors"
	"os"
	"path/filepath"
	"testing"
	"time"
)

func TestEditKeepsLinksAndPermissions(t *testing.T) {
	root := t.TempDir()
	h := NewHost(root, time.Now())
	path := h.Home("conf/a.lua")
	edit := func(to string) {
		t.Helper()
		if err := h.Edit(path, func(string) (string, error) { return to, nil }); err != nil {
			t.Fatal(err)
		}
	}
	edit("one\n")
	file := h.Path(path)
	kept := filepath.Join(root, "kept.lua")
	for _, err := range []error{os.Chmod(file, 0o600), os.Rename(file, kept), os.Symlink(kept, file)} {
		if err != nil {
			t.Fatal(err)
		}
	}
	edit("two\n")
	data, _ := os.ReadFile(kept)
	info, _ := os.Stat(kept)
	link, _ := os.Lstat(file)
	if string(data) != "two\n" || info.Mode().Perm() != 0o600 || link.Mode()&os.ModeSymlink == 0 {
		t.Errorf("%q %v %v", data, info.Mode(), link.Mode())
	}
	if err := h.Edit(path, func(string) (string, error) { return "x", errors.New("no") }); err == nil {
		t.Error("a failed edit was reported as done")
	}
	if data, _ := os.ReadFile(kept); string(data) != "two\n" {
		t.Errorf("a failed edit left %q", data)
	}
	left, _ := filepath.Glob(filepath.Dir(file) + "/.*")
	if len(left) > 0 {
		t.Errorf("left behind: %v", left)
	}
}
