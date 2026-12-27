package rows

import (
	"maps"
	"strings"
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
)

// What atmosd says of a part of the desktop is told: what it is for, and what stops with it before it is ended. Of two
// of one name, the numbers come first.
func TestPartsOfTheDesktopSayWhatTheyAreFor(t *testing.T) {
	program := func(pid, name string, more metric.Row) metric.Row {
		row := metric.Row{"pid": pid, "name": name, "cpu": 1.0, "memory": 1.0, "user": "me", "own": true,
			"parts": 1.0, "app": "", "icon": ""}
		maps.Copy(row, more)
		return row
	}
	games := metric.Row{"role": "Games and old apps", "ending": "All of them close."}
	m := machinetest.Table(machinetest.MadeUp(), "system.processes",
		program("1", "pipewire", metric.Row{"role": "Sound and recording"}),
		program("2", "Xwayland", games),
		program("3", "Xwayland", games),
		program("5", "vim", metric.Row{}),
		program("7", "systemd", metric.Row{"role": "System services", "user": "root", "own": false}),
		program("8", "fwupd", metric.Row{"about": "Firmware update daemon", "user": "root", "own": false}),
		program("9", "python3", metric.Row{"about": "runs http.server"}),
		program("10", "python3", metric.Row{"about": "runs backup.py"}),
	)
	all := Processes(m)
	want := []string{
		"Sound and recording · process 1",
		"Process 2 · Games and old apps",
		"Process 3 · Games and old apps",
		"Process 5",
		"System services · process 7 · root",
		"Firmware update daemon · process 8 · root",
		"Runs http.server · process 9",
		"Runs backup.py · process 10",
	}
	var got []string
	for _, e := range all {
		got = append(got, e.Detail.String())
	}
	if !sameStrings(got, want) {
		t.Errorf("details %q, want %q", got, want)
	}
	asks := func(i int) []string {
		var out []string
		for _, b := range all[i].Buttons {
			out = append(out, b.Asks.Body)
		}
		return out
	}
	if got := asks(1); !sameStrings(got, []string{"All of them close.", "All of them close."}) {
		t.Errorf("asks of 2: %q", got)
	}
	if got := asks(3); len(got) != 2 || !strings.HasPrefix(got[0], "Process 5 is asked to close") {
		t.Errorf("asks of 5: %q", got)
	}
}

// However many threads a program keeps busy, its load has room in a narrow window.
func TestAHeavyLoadIsToldInFewLetters(t *testing.T) {
	load := func(cpu float64) string {
		m := machinetest.Table(machinetest.MadeUp(), "system.processes",
			metric.Row{"pid": "1", "name": "a", "cpu": cpu, "memory": 1.0, "user": "me", "own": true,
				"parts": 1.0, "app": "", "icon": ""})
		return Processes(m)[0].Value
	}
	for cpu, want := range map[float64]string{0.04: "0.0%", 7.25: "7.2%", 99.94: "99.9%", 99.96: "100%", 104.4: "104%", 2613.6: "2614%"} {
		if got := load(cpu); got != want {
			t.Errorf("load %v: got %q, want %q", cpu, got, want)
		}
	}
}
