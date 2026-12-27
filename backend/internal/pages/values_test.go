package pages

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/words"
)

// The values of settings are written for people, and what the log says of them is read back as their value.
func TestValuesAreWrittenForPeople(t *testing.T) {
	named := func(name string) metric.Metric {
		m, ok := metric.Named(name)
		if !ok {
			t.Fatalf("there is no metric %s", name)
		}
		return m
	}
	for _, c := range []struct {
		name string
		v    any
		want string
	}{
		{"idle.lock", 0.0, "Never"},
		{"idle.lock", 300.0, "5 min"},
		{"power.profile", "power-saver", "Saver"},
		{"system.channel", "stable", "Stable"},
		{"input.sensitivity", -0.001, "0.00"},
		{"windows.inactive_opacity", 0.95, "95%"},
	} {
		if got := words.Value(named(c.name), c.v, ""); got != c.want {
			t.Errorf("%s %v is written %q, not %q", c.name, c.v, got, c.want)
		}
	}
	if got := logged(named("audio.muted"), "true"); got != true {
		t.Errorf("a logged flag is %v", got)
	}
	if got := logged(named("audio.volume"), "40"); got != 40.0 {
		t.Errorf("a logged level is %v", got)
	}
	if got := logged(named("audio.volume"), "loud"); got != nil {
		t.Errorf("a logged word for a level is %v", got)
	}
}
