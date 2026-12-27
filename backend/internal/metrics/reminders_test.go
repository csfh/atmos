package metrics

import (
	"fmt"
	"slices"
	"strings"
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

// A reminder is set for a time as people type it. "2:30" is the next one on a clock of twelve hours, and in the night
// on one of twenty-four.
func TestTheTimeOfAReminderIsReadAsPeopleTypeIt(t *testing.T) {
	const noTime, short, long = "the time has to look like", "at least 1 min", "up to 24 h"
	for _, c := range []struct {
		typed  string
		twelve bool
		want   int
		why    string
	}{
		{"30", true, 30, ""}, {"05", true, 5, ""}, {" 1 H 20 ", true, 80, ""}, {"1h 20min", true, 80, ""},
		{"1 hour 20 minutes", true, 80, ""}, {"1,5 hours", true, 90, ""}, {"90 s", true, 2, ""}, {"2 min 30", true, 3, ""},
		{"24 h", true, 1440, ""},
		{"14:30", true, 90, ""}, {"2:30", true, 90, ""}, {"2:30", false, 13*60 + 30, ""}, {"02:30", true, 13*60 + 30, ""},
		{"11:00", true, 10 * 60, ""}, {"12:15", true, 11*60 + 15, ""}, {"0:00", true, 11 * 60, ""},
		{"2:30 PM", false, 90, ""}, {"2pm", true, 60, ""}, {"12 am", true, 11 * 60, ""}, {"12:15pm", true, 23*60 + 15, ""},
		{"soon", true, 0, noTime}, {"", true, 0, noTime}, {"24:30", true, 0, noTime}, {"14:3", true, 0, noTime},
		{"14:60", true, 0, noTime}, {"14:30 pm", true, 0, noTime}, {"pm", true, 0, noTime}, {":30", true, 0, noTime},
		{"1:20:30", true, 0, noTime}, {"5 months", true, 0, noTime}, {"5 px", true, 0, noTime},
		{"0", true, 0, short}, {"-5", true, 0, short}, {"24 h 1 min", true, 0, long},
	} {
		root := t.TempDir()
		format := map[bool]string{true: "h:mm AP", false: "HH:mm"}[c.twelve]
		writeAt(t, root, "/home/user/"+shellConfig, `{"bar": {"layout": {"center": [{"id": "omarchy.clock", "format": "`+format+`"}]}}}`)
		h := metric.NewHost(root, time.Date(2026, 12, 25, 13, 0, 0, 0, time.UTC))
		got, err := untilReminder(h, c.typed)
		if got != c.want || (err != nil) != (c.why != "") || err != nil && !strings.Contains(err.Error(), c.why) {
			t.Errorf("%q: %d minutes, %v, want %d%s", c.typed, got, err, c.want, c.why)
		}
	}
}
