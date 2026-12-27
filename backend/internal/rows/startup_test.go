package rows

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
)

// What starts at login says what it is for, if it does, and then the command, which can be copied.
func TestStartupAppsSayWhatTheyAreFor(t *testing.T) {
	m := machinetest.Table(machinetest.MadeUp(), "apps.startup",
		metric.Row{"id": "Tray", "name": "Tray", "command": "tray --quiet", "icon": "", "on": true, "comment": "Shows print jobs."},
		metric.Row{"id": "Keys", "name": "Keys", "command": "keys", "icon": "", "on": true, "comment": "Remembers passwords"},
		metric.Row{"id": "Folders", "name": "Folders", "command": "update-folders", "icon": "", "on": true},
		metric.Row{"id": "Notes", "name": "Notes", "command": "notes --hidden", "icon": "", "on": true, "comment": "notes"},
		metric.Row{"id": "Sync", "name": "Sync", "command": "sync", "icon": "", "on": true},
	)
	want := []struct{ detail, copies string }{
		{"Shows print jobs · tray --quiet", "tray --quiet"},
		{"Remembers passwords", ""},
		{"update-folders", "update-folders"},
		{"notes --hidden", "notes --hidden"},
		{"", ""},
	}
	all := Startup(m)
	if len(all) != len(want) {
		t.Fatalf("%d rows, want %d", len(all), len(want))
	}
	for i, e := range all {
		if e.Detail.String() != want[i].detail || e.Code != want[i].copies {
			t.Errorf("%s: detail %q code %q, want %q %q", e.Key, e.Detail, e.Code, want[i].detail, want[i].copies)
		}
	}
}
