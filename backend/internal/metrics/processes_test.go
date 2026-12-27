package metrics

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// aProcess is one of a made-up machine, with 100 pages in memory of which it shares 60.
type aProcess struct {
	pid, name, parent, job, exe, line, began string
	busy                                     int
}

func (p aProcess) write(t *testing.T, root string) {
	t.Helper()
	dir := filepath.Join(root, "proc", p.pid)
	if err := os.RemoveAll(dir); err != nil {
		t.Fatal(err)
	}
	if err := os.MkdirAll(dir, 0o755); err != nil {
		t.Fatal(err)
	}
	for name, text := range map[string]string{
		"stat":    fmt.Sprintf("%s (%s) S %s %s 1 0 -1 0 0 0 0 0 %d 1 0 0 20 0 1 0 %s 0 100 0", p.pid, p.name, p.parent, p.job, p.busy, p.began),
		"statm":   "900 100 60 0 0 0 0",
		"cmdline": p.line + "\x00\x00",
	} {
		if err := os.WriteFile(filepath.Join(dir, name), []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	if p.exe != "" {
		if err := os.Symlink(p.exe, filepath.Join(dir, "exe")); err != nil {
			t.Fatal(err)
		}
	}
}

func TestAtmosdDoesNotEndItself(t *testing.T) {
	h := metric.NewHost(t.TempDir(), time.Now())
	for _, action := range []string{"system.end_process", "system.kill_process"} {
		_, err := h.Act(action, map[string]any{"pid": strconv.Itoa(os.Getpid())})
		if err == nil || !strings.Contains(err.Error(), "Atmos needs this program") {
			t.Errorf("%s: %v", action, err)
		}
	}
	if did := strings.Join(h.Did(), ""); did != "" {
		t.Errorf("it ran %q", did)
	}
}

// What kill says is told in plain words.
func TestWhyAProgramWasNotEnded(t *testing.T) {
	for said, want := range map[string]string{
		"kill: sending signal to 77 failed: No such process":         "this program has already ended",
		"kill: sending signal to 77 failed: Operation not permitted": "this program belongs to another user",
		"kill: is not installed":                                     "kill: is not installed",
	} {
		if got := notEnded(errors.New(said)); got.Error() != want {
			t.Errorf("%q is told as %q, not %q", said, got, want)
		}
	}
	if notEnded(nil) != nil {
		t.Error("a program that was ended has a problem")
	}
}

func TestOwner(t *testing.T) {
	root := t.TempDir()
	for name, text := range map[string]string{
		"etc/passwd":    "root:x:0:0::/root:/bin/sh\nsystemd-resolve:x:974:974::/:/bin/nologin\nsystemd-timesync:x:973:973::/:/bin/nologin\n",
		"proc/5/status": "Name:\tresolved\nUid:\t974\t974\t974\t974\n",
		"proc/6/status": "Name:\tnobody knows\nUid:\t61000\t61000\t61000\t61000\n",
	} {
		file := filepath.Join(root, name)
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	h := metric.NewHost(root, time.Now())
	for pid, want := range map[string]string{"5": "systemd-resolve", "6": "account 61000", "7": ""} {
		if got := owner(h, pid); got != want {
			t.Errorf("process %s is of %q, not %q", pid, got, want)
		}
	}
}
