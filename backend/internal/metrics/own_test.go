package metrics

import (
	"testing"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// What somebody chose in an older window counts until they choose something else, also if that is nothing.
func TestWhatTheWindowKeptIsTakenOver(t *testing.T) {
	h := NewHost(t.TempDir(), time.Now())
	write := func(path, text string) {
		t.Helper()
		if err := h.Edit(h.Home(path), func(string) (string, error) { return text, nil }); err != nil {
			t.Fatal(err)
		}
	}
	pages := func() string {
		text, err := kept(h.Fresh(), favorites, "favorites", " ")
		if err != nil {
			t.Fatal(err)
		}
		return text
	}
	if got := pages(); got != "" {
		t.Errorf("without a file they are %q", got)
	}
	write(windowFile, `{"favorites": ["sound", "bar"], "ignored": ["disk /: full", "Hyprland: no such option"], "folded": true}`)
	if got := pages(); got != "sound bar" {
		t.Errorf("they are %q", got)
	}
	if got, err := ignoredProblems(h.Fresh()); err != nil || len(got) != 2 || got[1] != "Hyprland: no such option" {
		t.Errorf("ignored are %q, %v", got, err)
	}
	none := ""
	if err := setOwn(h, favorites, &none, nil); err != nil {
		t.Fatal(err)
	}
	if got := pages(); got != "" {
		t.Errorf("once there are none they are %q", got)
	}
}

// A disk that is nearly full is another problem than one that is full, and complaints are the same whatever their
// number is.
func TestAProblemIsKnownByWhatIsWrong(t *testing.T) {
	for _, c := range []struct{ name, reason, key string }{
		{"disk /", "96 % full", "disk /: full"},
		{"disk /", "98 % full", "disk /: full"},
		{"disk /", "99 % full", "disk /: full to the brim"},
		{"Hyprland 2", "no such option", "Hyprland: no such option"},
		{"Hyprland input.lua:2", "no such option", "Hyprland input.lua:2: no such option"},
		{"services.user a.service", "This service failed", "services.user a.service: This service failed"},
	} {
		if got := problemKey(Row{"name": c.name, "reason": c.reason}); got != c.key {
			t.Errorf("%s, %s is known by %q", c.name, c.reason, got)
		}
	}
}
