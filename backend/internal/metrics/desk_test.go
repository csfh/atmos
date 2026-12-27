package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestTheShellSaysWhoKeepsItAwake(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	d := &desk{h: h}
	says := func(file, text string) {
		t.Helper()
		_ = os.MkdirAll(filepath.Dir(file), 0o755)
		if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	just := time.Now().UTC().Format("2006-01-02T15:04:05.000Z")
	for text, want := range map[string][2]bool{
		`{"enabled":true,"timers":{"screensaverLaunchGrace":false},"lastEvent":"starting","lastEventAt":""}`:                          {false, false},
		`{"enabled":false,"timers":{"screensaverLaunchGrace":false},"lastEvent":"starting","lastEventAt":""}`:                         {true, false},
		`{"enabled":true,"timers":{"screensaverLaunchGrace":true},"lastEvent":"idle-monitor: active","lastEventAt":"` + just + `"}`:   {false, true},
		`{"enabled":true,"timers":{},"lastEvent":"process-start: lock omarchy-system-lock","lastEventAt":"` + just + `"}`:             {false, true},
		`{"enabled":true,"timers":{},"lastEvent":"process-start: lock omarchy-system-lock","lastEventAt":"2026-01-01T10:00:00.000Z"}`: {false, false},
	} {
		says(filepath.Join(root, "commands/omarchy-shell idle status"), text)
		if got := [2]bool{d.keptAwake(), d.selfMade()}; got != want {
			t.Errorf("%s: %v", text, got)
		}
	}
	// Without the shell, its switch still counts.
	says(filepath.Join(root, "commands/omarchy-shell idle status"), "")
	if d.keptAwake() {
		t.Error("kept awake by nothing")
	}
	says(h.Path(h.Home(omarchyState+"indicators/stay-awake")), "")
	if !d.keptAwake() {
		t.Error("the switch doesn't count")
	}
}
