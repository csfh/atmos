package metrics

import (
	"testing"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func TestWhatAnOlderWindowKeptIsTakenOver(t *testing.T) {
	h := NewHost(t.TempDir(), time.Now())
	write := func(text string) {
		t.Helper()
		if err := h.Edit(h.Home(formerWindowFile), func(string) (string, error) { return text, nil }); err != nil {
			t.Fatal(err)
		}
	}
	takeOver := func(want string) {
		t.Helper()
		if err := TakeOver(h.Fresh()); err != nil {
			t.Fatal(err)
		}
		if got, err := h.Fresh().Text(h.Home(ownSettings)); err != nil || got != want {
			t.Errorf("%v: %s", err, got)
		}
		if h.Fresh().Exists(h.Home(formerWindowFile)) {
			t.Error("the old file is still there")
		}
	}
	takeOver("")
	write(`{"favorites": [], "colors": [["accent", "#fff"]], "folded": false, "span": "Day", "turned": []}`)
	takeOver("")
	write(`{"favorites": ["sound", "bar"], "ignored": ["disk /: full", "Hyprland: no such option"], "folded": true,
		"span": "Month", "turned": ["software.packages", "services.user 2"]}`)
	want := `{
  "atmos.chart_span": "month",
  "atmos.compact_sidebar": true,
  "atmos.favorites": "sound bar",
  "atmos.list_orders": "software.packages 1, services.user 2",
  "diagnostics.ignored": "disk /: full\nHyprland: no such option"
}
`
	takeOver(want)
	takeOver(want) // it is there only once
	// Whoever knows better can still get at it.
	write(`not JSON`)
	if err := TakeOver(h.Fresh()); err == nil || !h.Fresh().Exists(h.Home(formerWindowFile)) {
		t.Errorf("%v, and the file is gone", err)
	}
}

// A disk that is nearly full is another problem than one that is full, and complaints are the same whatever their
// number is.
func TestAProblemIsKnownByWhatIsWrong(t *testing.T) {
	for _, c := range []struct {
		problem Row
		key     string
	}{
		{Row{"name": "disk /", "reason": "96% full", "used": 96.0}, "disk /: full"},
		{Row{"name": "disk /", "reason": "98% full", "used": 98.0}, "disk /: full"},
		{Row{"name": "disk /", "reason": "99% full", "used": 99.0}, "disk /: full to the brim"},
		{Row{"name": "Hyprland 2", "reason": "no such option"}, "Hyprland: no such option"},
		{Row{"name": "Hyprland input.lua:2", "reason": "no such option"}, "Hyprland input.lua:2: no such option"},
		{Row{"name": "services.user a.service", "reason": "This service failed"}, "services.user a.service: This service failed"},
	} {
		if got := problemKey(c.problem); got != c.key {
			t.Errorf("%v is known by %q", c.problem, got)
		}
	}
}
