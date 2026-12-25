package metrics

import (
	"os"
	"path/filepath"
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

func TestStored(t *testing.T) {
	for bytes, want := range map[float64]string{0: "0 B", 999: "999 B", 16384: "16.4 KB", 999600: "1 MB", 27426648064: "27.4 GB", 134305222656: "134 GB", 2e12: "2 TB"} {
		if got := stored(bytes); got != want {
			t.Errorf("%v is %q instead of %q", bytes, got, want)
		}
	}
}
