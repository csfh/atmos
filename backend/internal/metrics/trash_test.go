package metrics

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestTheTrashSaysHowMuchRoomItTakes(t *testing.T) {
	root := machine(t, "before")
	says := func(want string) {
		t.Helper()
		if got, err := trash(metric.NewHost(root, time.Now())); got != want || err != nil {
			t.Errorf("%q, %v instead of %q", got, err, want)
		}
	}
	says("27.4 GB")
	at := filepath.Join(root, "home/user/.local/share/Trash")
	if err := os.RemoveAll(at); err != nil {
		t.Fatal(err)
	}
	says("Empty")
	// What was deleted last leaves its folders behind.
	if err := os.MkdirAll(filepath.Join(at, "files"), 0o755); err != nil {
		t.Fatal(err)
	}
	says("Empty")
}

// Of two things that were thrown away from the same place the last one comes back, and nothing is overwritten by it.
func TestWhatWasThrownAwayComesBack(t *testing.T) {
	root := t.TempDir()
	put := func(file, text string) {
		t.Helper()
		if err := errors.Join(os.MkdirAll(filepath.Dir(root+file), 0o755), os.WriteFile(root+file, []byte(text), 0o644)); err != nil {
			t.Fatal(err)
		}
	}
	h := metric.NewHost(root, time.Now())
	at, bin := h.Home("notes.txt"), h.Home(".local/share/Trash")+"/"
	put(bin+"files/notes.txt", "older")
	put(bin+"info/notes.txt.trashinfo", "[Trash Info]\nPath="+at+"\nDeletionDate=2026-12-20T18:02:11\n")
	put(bin+"files/notes.2.txt", "newer")
	put(bin+"info/notes.2.txt.trashinfo", "[Trash Info]\nPath="+at+"\nDeletionDate=2026-12-21T07:00:00\n")
	// A note that can't be read is about something else.
	if err := os.Mkdir(root+bin+"info/broken.trashinfo", 0o755); err != nil {
		t.Fatal(err)
	}
	if err := restore(h, at); err != nil {
		t.Fatal(err)
	}
	if text, _ := os.ReadFile(root + at); string(text) != "newer" || h.Exists(bin+"info/notes.2.txt.trashinfo") {
		t.Errorf("%q came back", text)
	}
	if err := restore(h.Fresh(), at); err == nil || !strings.Contains(err.Error(), "another notes.txt now") {
		t.Errorf("the older one replaced it: %v", err)
	}
}

func TestStored(t *testing.T) {
	for bytes, want := range map[float64]string{0: "0 B", 999: "999 B", 16384: "16.4 KB", 999600: "1 MB", 27426648064: "27.4 GB", 134305222656: "134 GB", 2e12: "2 TB"} {
		if got := stored(bytes); got != want {
			t.Errorf("%v is %q instead of %q", bytes, got, want)
		}
	}
}
