package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// The examples are the names that Omarchy's own menu has for them.
func TestAClockFormatIsShownAsAnExample(t *testing.T) {
	for format, want := range map[string]string{
		"dddd HH:mm": "Sunday 14:30", "dddd h:mm:ss AP": "Sunday 2:30:05 PM", "h:mm AP": "2:30 PM",
		"ddd d MMM HH:mm": "Sun 3 May 14:30", "d MMMM 'W'ww yyyy": "3 May W18 2026",
		"yyyy-MM-dd HH:mm": "2026-05-03 14:30", "HH\n—\nmm": "14 — 30", "h\n—\nmm\nAP": "2 — 30 PM",
		"dd\nMMM\n'W'ww\n''yy": "03 May W18 '26",
		// And of what somebody may have written.
		"h:mm": "14:30", "hh.mm ap": "02.30 pm", "h 'o''clock'": "14 o'clock", "'at' H": "at 14", "'open": "open", "": "",
	} {
		if got := clockExample(format); got != want {
			t.Errorf("%q: %q, not %q", format, got, want)
		}
	}
}

func TestOneOfTheirOwnIsOfferedToo(t *testing.T) {
	count := len(clockFormats["format"])
	for now, want := range map[string]int{"": count, "HH:mm": count, "hh:mm": count, "HH.mm": count + 1} {
		options := clockOptions("format", now)
		var found bool
		labels := map[string]bool{}
		for _, o := range options {
			found = found || o.Value == now
			labels[o.Label] = true
		}
		if len(options) != want || len(labels) != want || !found && now != "" {
			t.Errorf("%q: %v", now, options)
		}
	}
}

func TestTheClockOfTheBar(t *testing.T) {
	for config, want := range map[string]string{
		`{"bar": {"layout": {"right": [{"id": "omarchy.clock", "format": "HH:mm"}], "left": ["x", {"id": "omarchy.clock", "format": "h AP"}]}}}`: "h AP",
		`{"bar": {"layout": {"right": [{"id": "omarchy.clock"}]}}}`:                                                                              "dddd HH:mm",
		`{"bar": {"layout": {"right": ["omarchy.clock"]}}}`:                                                                                      "dddd HH:mm",
		`{"bar": {"layout": {"right": [{"id": "omarchy.audio"}]}}}`:                                                                              "",
		`{}`: "",
	} {
		root := t.TempDir()
		h := metric.NewHost(root, time.Now())
		file := h.Path(h.Home(shellConfig))
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(config), 0o644); err != nil {
			t.Fatal(err)
		}
		got, err := clockFormat(h, "format")
		if got != want || (err != nil) != (want == "") {
			t.Errorf("%s: %q, %v", config, got, err)
		}
	}
}

func TestTheDayThatTheCalendarBeginsWith(t *testing.T) {
	root := machine(t, "before")
	bar := filepath.Join(root, "home/user", shellConfig)
	// What Omarchy makes of each.
	for set, want := range map[string]string{
		`"monday"`: "monday", `" Sat "`: "saturday", `0`: "sunday", `8`: "monday", `-1`: "saturday", `"3"`: "wednesday",
		`""`: "automatic", `null`: "automatic", `"soon"`: "automatic", `true`: "automatic",
	} {
		text := `{"bar": {"layout": {"left": [{"id": "omarchy.clock", "weekStartDay": ` + set + `}]}}}`
		if err := os.WriteFile(bar, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
		if got, err := weekStart(metric.NewHost(root, time.Now())); got != want || err != nil {
			t.Errorf("%s: %q, %v", set, got, err)
		}
	}
}
