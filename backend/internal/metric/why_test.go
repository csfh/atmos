package metric

import (
	"errors"
	"fmt"
	"io/fs"
	"os"
	"path/filepath"
	"syscall"
	"testing"
)

func TestWhatGoesWrongWithAFileIsToldPlainly(t *testing.T) {
	home := t.TempDir()
	t.Setenv("HOME", home)
	at := func(name string, err error) error {
		return &fs.PathError{Op: "open", Path: filepath.Join(home, name), Err: err}
	}
	for want, err := range map[string]error{
		"~/a.jpg doesn't exist":                       at("a.jpg", syscall.ENOENT),
		"access to ~/a.jpg was denied":                at("a.jpg", syscall.EACCES),
		"access to ~/shut was denied":                 at("shut/.a.md.atmos-123", syscall.EACCES),
		"there is no space left for ~/a.md":           at("a.md", syscall.ENOSPC),
		"~/a.md is on a read-only drive":              at("a.md", syscall.EROFS),
		"~/a is a folder":                             at("a", syscall.EISDIR),
		"~/a: input/output error":                     at("a", syscall.EIO),
		"/sys/x doesn't exist":                        &fs.PathError{Op: "open", Path: "/sys/x", Err: syscall.ENOENT},
		"the settings can't be read: ~/a is a folder": fmt.Errorf("the settings can't be read: %w", at("a", syscall.EISDIR)),
		"access to ~/b was denied":                    &os.LinkError{Op: "rename", Old: home + "/a", New: home + "/b", Err: syscall.EPERM},
		"no battery":                                  Absent("no battery"),
		"odd":                                         errors.New("odd"),
	} {
		if got := Why(err); got != want {
			t.Errorf("%v is told as %q, not %q", err, got, want)
		}
	}
	// What really happens, not only what is made up here.
	_, err := os.Stat(filepath.Join(home, "gone.jpg"))
	if got := Why(err); got != "~/gone.jpg doesn't exist" {
		t.Errorf("a missing file is told as %q", got)
	}
}
