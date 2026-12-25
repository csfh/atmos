package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Without a microphone nothing can use one, and one that nobody uses says so.
func TestTheUseOfTheMicrophone(t *testing.T) {
	for name, c := range map[string]struct{ sources, want, fails string }{
		"nobody":        {`[{"index": 3, "name": "mic"}]`, "None", ""},
		"no microphone": {`[{"index": 1, "name": "speakers.monitor", "monitor_source": "speakers"}]`, "", "no microphone"},
	} {
		root := t.TempDir()
		if err := os.MkdirAll(filepath.Join(root, "commands"), 0o755); err != nil {
			t.Fatal(err)
		}
		for list, answer := range map[string]string{"sources": c.sources, "source-outputs": "[]"} {
			if err := os.WriteFile(filepath.Join(root, "commands", "pactl -f json list "+list), []byte(answer), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		got, err := usesMicrophone(metric.NewHost(root, time.Now()))
		why := ""
		if err != nil {
			why = err.Error()
		}
		if got != c.want || why != c.fails {
			t.Errorf("%s: %q, %q", name, got, why)
		}
	}
}
