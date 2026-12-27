package metrics

import (
	"os"
	"path/filepath"
	"reflect"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestDispatched(t *testing.T) {
	for want, b := range map[string][2]string{
		"":                         {"__lua", ""},
		"Runs a command":           {"HL.Dispatcher(exec_cmd)", "476"},
		"Runs foot -e top":         {"exec", "foot -e top"},
		"Close the window":         {"killactive", ""},
		"Movefocus l":              {"movefocus", "l"},
		"Workspace toggle special": {"HL.Dispatcher(workspace.toggle_special)", "12"},
	} {
		if got := dispatched(b[0], b[1]); got != want {
			t.Errorf("%v: %q, not %q", b, got, want)
		}
	}
}

// Keys do several things at once if these are bound alike, not if one is for another mode, for when
// the keys are held, or for when they are let go.
func TestSharedShortcuts(t *testing.T) {
	root := t.TempDir()
	binds := `{"binds": [
		{"modmask": 8, "key": "TAB", "description": "Next"},
		{"modmask": 8, "key": "tab", "description": "Raise"},
		{"modmask": 8, "key": "TAB", "description": "Let go", "release": true},
		{"modmask": 8, "key": "TAB", "description": "Hold", "longPress": true},
		{"modmask": 8, "key": "TAB", "description": "Resize", "submap": "resize"},
		{"modmask": 9, "key": "TAB", "description": "Previous"}]}`
	if err := os.WriteFile(filepath.Join(root, "hyprland.json"), []byte(binds), 0o644); err != nil {
		t.Fatal(err)
	}
	rows, err := shortcuts(metric.NewHost(root, time.Now()))
	if err != nil {
		t.Fatal(err)
	}
	want := map[string][]string{"Next": {"Raise"}, "Raise": {"Next"}, "Let go": {}, "Hold": {}, "Resize": {}, "Previous": {}}
	if len(rows) != len(want) {
		t.Fatalf("%d shortcuts", len(rows))
	}
	for _, row := range rows {
		if !reflect.DeepEqual(row["also"], want[row["does"].(string)]) {
			t.Errorf("%v also does %q", row["does"], row["also"])
		}
	}
}
