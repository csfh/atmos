package metrics

import (
	"errors"
	"strings"
	"testing"
	"time"
)

// What was found is used again for a while, but not once packages have changed, somebody asks, or it failed.
func TestLookedForUpdates(t *testing.T) {
	var l looked
	var fails error
	looks := 0
	look := func() (string, error) { looks++; return "found", fails }
	before, after := time.Unix(1, 0), time.Unix(2, 0)
	for _, c := range []struct {
		name     string
		packages time.Time
		again    bool
		age      time.Duration
		fails    error
		looks    int
	}{
		{"first", before, false, 0, nil, 1},
		{"next visit", before, false, time.Minute, nil, 0},
		{"asked", before, true, 0, nil, 1},
		{"after that", before, false, 0, nil, 0},
		{"packages changed", after, false, 0, nil, 1},
		{"old", after, false, lookedFor, nil, 1},
		{"clock was set back", after, false, -time.Hour, nil, 1},
		{"offline", after, true, 0, errors.New("offline"), 1},
		{"still offline", after, false, 0, errors.New("offline"), 1},
		{"online", after, false, 0, nil, 1},
	} {
		l.at, looks, fails = l.at.Add(-c.age), 0, c.fails
		out, err := l.get("/", c.packages, c.again, look)
		if looks != c.looks || err != c.fails || (err == nil && out != "found") {
			t.Errorf("%s: %q, %v after %d looks", c.name, out, err, looks)
		}
	}
}

// The daemon and the reminder look in the same folder, so they have to take turns the same way.
func TestLookingTakesTurns(t *testing.T) {
	const folder, turns = "/.cache/atmos/updates", `flock -o "`
	for name, text := range map[string]string{"daemon": lookForUpdates, "reminder": reminderService} {
		if !strings.Contains(text, folder) || !strings.Contains(text, turns) {
			t.Errorf("the %s doesn't: %s", name, text)
		}
	}
}
