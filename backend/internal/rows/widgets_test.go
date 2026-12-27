package rows

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
)

// A widget says what it shows, and what it replaces.
func TestWidgetSaysWhatItShows(t *testing.T) {
	row := func(id, about, replaces string) metric.Row {
		return metric.Row{"id": id, "name": "", "about": about, "replaces": replaces, "on": true, "section": "left", "at": 0.0, "own": false}
	}
	m := machinetest.Table(machinetest.MadeUp(), "bar.widgets",
		row("omarchy.clock", "Date/time label", ""),
		row("omarchy.new", "Something new.", ""),
		row("me.clock", "Date/time label", "Clock"),
		row("me.shelf", "Holds files.", ""),
	)
	var got []string
	for _, e := range Widgets(m) {
		got = append(got, e.Detail.String())
	}
	want := []string{"Time and date, with a calendar", "Something new", "Replaces the widget Clock", "Holds files"}
	for i := range want {
		if i >= len(got) || got[i] != want[i] {
			t.Fatalf("got %q, want %q", got, want)
		}
	}
}

// What is in the drawer of the tray can't be seen without that.
func TestWidgetInTheDrawerNeedsTheTray(t *testing.T) {
	inDrawer := func(tray bool) string {
		row := func(id string, on bool, section string) metric.Row {
			return metric.Row{"id": id, "name": "", "about": "Mail", "replaces": "", "on": on, "section": section, "at": 0.0, "own": false}
		}
		m := machinetest.Table(machinetest.MadeUp(), "bar.widgets", row("omarchy.tray", tray, "right"), row("me.mail", true, "tray"))
		all := Widgets(m)
		return all[len(all)-1].Detail.String()
	}
	if got := inDrawer(true); got != "In the system tray · Mail" {
		t.Errorf("got %q", got)
	}
	if got := inDrawer(false); got != "Not visible while System tray is off" {
		t.Errorf("got %q", got)
	}
}
