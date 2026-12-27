package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Omarchy is asked about the night light only where something could be tinting the screen.
func TestNightLightIsAskedOnlyWhenItRuns(t *testing.T) {
	const head = "Num       RefCount Protocol Flags    Type St Inode Path\n"
	const other = "0000000000000000: 00000002 00000000 00010000 0001 01 10 /run/user/1000/hypr/a/.socket.sock\n"
	const sunset = "0000000000000000: 00000002 00000000 00010000 0001 01 11 /run/user/1000/hypr/a/.hyprsunset.sock\n"
	for _, c := range []struct {
		name, sockets, answer string
		on, fails             bool
	}{
		{"nothing runs, and nothing is asked", head + other, "", false, false},
		{"it runs and is on", head + other + sunset, `{"enabled":true,"temperature":4000}`, true, false},
		{"it runs and is off", head + sunset, `{"enabled":false,"temperature":6500}`, false, false},
		{"it runs and doesn't answer", head + sunset, "", false, true},
		{"the kernel doesn't say", "", `{"enabled":true,"temperature":4000}`, true, false},
	} {
		root := t.TempDir()
		write := func(file, text string) {
			if text == "" {
				return
			}
			file = filepath.Join(root, file)
			if err := os.MkdirAll(filepath.Dir(file), 0o700); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(file, []byte(text), 0o600); err != nil {
				t.Fatal(err)
			}
		}
		write("proc/net/unix", c.sockets)
		write("commands/omarchy-toggle-nightlight --status", c.answer)
		light, err := nightLight(metric.NewHost(root, time.Now()))
		if light.Enabled != c.on || (err != nil) != c.fails {
			t.Errorf("%s: %+v, %v", c.name, light, err)
		}
	}
}

func TestSummoned(t *testing.T) {
	for said, fails := range map[string]bool{"ok\n": false, "": false, "unknown\n": true} {
		if err := summoned(said, "clipboard"); (err != nil) != fails {
			t.Errorf("%q: %v", said, err)
		}
	}
}
