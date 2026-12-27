package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// A browser that runs still opens windows after the machine has another name.
func TestBrowsersFollowTheNameOfTheMachine(t *testing.T) {
	root := t.TempDir()
	config := filepath.Join(root, "home/user/.config")
	for _, dir := range []string{"google-chrome", "app/profile", "other", "odd", "file", "a/b/c"} {
		if err := os.MkdirAll(filepath.Join(config, dir), 0o700); err != nil {
			t.Fatal(err)
		}
	}
	name := filepath.Join(root, "proc/sys/kernel/hostname")
	if err := os.MkdirAll(filepath.Dir(name), 0o700); err != nil {
		t.Fatal(err)
	}
	for file, text := range map[string]string{name: "old\n", filepath.Join(config, "file/SingletonLock"): "old-1"} {
		if err := os.WriteFile(file, []byte(text), 0o600); err != nil {
			t.Fatal(err)
		}
	}
	locks := map[string][2]string{
		"google-chrome": {"old-123", "new-123"}, "app/profile": {"old-7", "new-7"},
		// Of another machine, no process, and deeper than a profile is.
		"other": {"older-5", "older-5"}, "odd": {"old-x", "old-x"}, "a/b/c": {"old-9", "old-9"},
	}
	for dir, held := range locks {
		if err := os.Symlink(held[0], filepath.Join(config, dir, "SingletonLock")); err != nil {
			t.Fatal(err)
		}
	}
	h := metric.NewHost(root, time.Now())
	if err := rename(h, "new"); err != nil {
		t.Fatal(err)
	}
	for dir, held := range locks {
		if now, _ := os.Readlink(filepath.Join(config, dir, "SingletonLock")); now != held[1] {
			t.Errorf("%s: %q", dir, now)
		}
		if all, _ := os.ReadDir(filepath.Join(config, dir)); len(all) != 1 {
			t.Errorf("%s has %d files", dir, len(all))
		}
	}
	if text, _ := os.ReadFile(filepath.Join(config, "file/SingletonLock")); string(text) != "old-1" {
		t.Errorf("a file became %q", text)
	}
}
