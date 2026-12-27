package search

import (
	"slices"
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
	_ "github.com/csfh/atmos/backend/internal/metrics"
)

// What is typed in a terminal is a name, or the start of one, or words as for the search of the window.
func TestNamesAreFoundByWords(t *testing.T) {
	for _, c := range []struct{ asked, metric, action string }{
		{"", "cpu.usage", "services.stop"},
		{"idle", "idle.lock", ""},
		{"night light", "displays.night_light", ""},
		{"refresh rate", "", "displays.set_mode"},
		{"timer", "", "notifications.add_reminder"},
		// It is drawn in a way of its own, and a setting like the others.
		{"wallpaper", "appearance.wallpaper", ""},
	} {
		found := Names(metric.All(), c.asked)
		if c.metric != "" && !slices.ContainsFunc(found.Metrics, func(m metric.Metric) bool { return m.Name == c.metric }) {
			t.Errorf("%q doesn't find %s", c.asked, c.metric)
		}
		if c.action != "" && !slices.ContainsFunc(found.Actions, func(a metric.Action) bool { return a.Name == c.action }) {
			t.Errorf("%q doesn't find %s", c.asked, c.action)
		}
		if c.asked != "" && len(found.Metrics) > 20 {
			t.Errorf("%q finds %d", c.asked, len(found.Metrics))
		}
	}
	if found := Names(metric.All(), "nothing.like"); len(found.Metrics)+len(found.Actions) > 0 {
		t.Error(found)
	}
}
