package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestSystemClock(t *testing.T) {
	for said, want := range map[string]string{
		"NTP=yes\nNTPSynchronized=yes\n": "Synchronized", "NTP=yes\nNTPSynchronized=no\n": "Not synchronized",
		// It can still be right, but nothing keeps it so.
		"NTP=no\nNTPSynchronized=yes\n": "Set manually", "NTP=no\nNTPSynchronized=no\n": "Set manually",
	} {
		root := t.TempDir()
		if err := os.Mkdir(filepath.Join(root, "commands"), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(filepath.Join(root, "commands", "timedatectl show"), []byte(said), 0o644); err != nil {
			t.Fatal(err)
		}
		if got, err := metric.NewHost(root, time.Now()).Value("system.clock"); got != want || err != nil {
			t.Errorf("%q: %v, %v", said, got, err)
		}
	}
}
