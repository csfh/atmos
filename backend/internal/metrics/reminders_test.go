package metrics

import (
	"fmt"
	"slices"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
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

// One that was canceled comes back for the time it was set for.
func TestAReminderComesBackForItsOwnTime(t *testing.T) {
	now := time.Unix(1_798_170_000, 0)
	for after, want := range map[time.Duration]int{20 * time.Second: 1, 80 * time.Minute: 80, 80*time.Minute + time.Second: 81} {
		h := metric.NewHost(machine(t, "before"), now)
		at := fmt.Sprintf("@%d", now.Add(after).Unix())
		if _, err := h.Act("notifications.add_reminder", metric.Args{"time": at, "message": "Tea"}); err != nil {
			t.Fatal(err)
		}
		if did, run := h.Did(), fmt.Sprintf("omarchy-reminder %d Tea", want); !slices.Contains(did, run) {
			t.Errorf("after %s: %q, want %q", after, did, run)
		}
	}
}
