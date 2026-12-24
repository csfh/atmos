package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// The local model has no program of its own: it is offered where it is set, and nowhere else.
func TestLocalModelIsOfferedWhereItIsSet(t *testing.T) {
	for now, want := range map[string][]string{"local": {"Pi", "Local model"}, "pi": {"Pi"}, "": {"Pi"}} {
		root := t.TempDir()
		for file, text := range map[string]string{"usr/bin/pi": "", "commands/omarchy-default-agent": now} {
			file = filepath.Join(root, file)
			if err := os.MkdirAll(filepath.Dir(file), 0o700); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(file, []byte(text), 0o700); err != nil {
				t.Fatal(err)
			}
		}
		options, err := installed(metric.NewHost(root, time.Now()), "omarchy-default-agent", agents)
		if err != nil {
			t.Fatal(err)
		}
		var got []string
		for _, o := range options {
			got = append(got, o.Label)
		}
		if len(got) != len(want) || got[0] != want[0] || got[len(got)-1] != want[len(want)-1] {
			t.Errorf("set to %q it offers %q, not %q", now, got, want)
		}
	}
}
