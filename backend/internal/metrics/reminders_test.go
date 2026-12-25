package metrics

import (
	"testing"
	"time"
)

// A time of the day is the next one, on the clock of this machine and also on the days when that is changed.
func TestAReminderComesAtATimeOfTheDay(t *testing.T) {
	zone, err := time.LoadLocation("America/New_York")
	if err != nil {
		t.Skip(err)
	}
	for _, c := range []struct {
		now, clock string
		want       int
	}{
		{"2026-12-25 14:00:00", "14:30", 30},
		{"2026-12-25 14:00:20", "14:30", 30},
		{"2026-12-25 14:29:59", "14:30", 1},
		{"2026-12-25 14:30:00", "14:30", 24 * 60},
		{"2026-12-31 23:00:00", "00:15", 75},
		{"2026-03-07 22:00:00", "08:00", 9 * 60},
		{"2026-10-31 22:00:00", "08:00", 11 * 60},
	} {
		now, err := time.ParseInLocation(time.DateTime, c.now, zone)
		if err != nil {
			t.Fatal(err)
		}
		clock, err := time.Parse("15:04", c.clock)
		if err != nil {
			t.Fatal(err)
		}
		if got := minutesUntil(now, clock); got != c.want {
			t.Errorf("%s at %s: %d minutes, want %d", c.clock, c.now, got, c.want)
		}
	}
}
