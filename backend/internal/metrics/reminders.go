package metrics

import (
	"errors"
	"fmt"
	"math"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// Omarchy keeps each reminder as a timer of systemd, and its message in a file with the same name.
var reminderUnit = regexp.MustCompile(`^omarchy-reminder-\d+m-\d+$`)

// longestReminder is a day: none outlives the session.
const longestReminder = 24 * 60

func init() {
	Register(Table{
		Name: "notifications.reminders", On: Every(5 * time.Second), Key: "unit",
		Columns: []Column{TextColumn("unit"), TextColumn("message"), NumberColumn("left", Seconds), NumberColumn("at", Moment), TextColumn("clock")},
		Read:    reminders,
	})
	Offer(Action{Name: "notifications.add_reminder", Takes: []Column{TextColumn("time"), TextColumn("message").Optional()}, Run: addReminder})
	Offer(Action{Name: "notifications.cancel_reminder", Takes: []Column{TextColumn("unit"), TextColumn("message").Optional(), NumberColumn("at", Moment).Optional()},
		Changes: func(h *Host, a Args) (Effect, error) {
			all, err := reminders(h)
			if err != nil {
				return Effect{}, err
			}
			i, err := thatReminder(all, a)
			if err != nil {
				return Effect{}, err
			}
			// It comes back for the time that it was set for.
			message := all[i].Text("message")
			again := Args{"time": fmt.Sprintf("@%.0f", all[i].Number("at")/1000), "message": message}
			return Effect{Of: message, Undo: Back("notifications.add_reminder", again)}, nil
		}, Run: cancelReminder})
}

// reminders are those that wait, the next one first.
func reminders(h *Host) ([]Row, error) {
	var all struct {
		Reminders []struct {
			Unit  string  `json:"unit"`
			Label string  `json:"label"`
			Left  float64 `json:"remainingSeconds"`
			At    float64 `json:"at"`
		} `json:"reminders"`
	}
	if err := askJSON(h, &all, "omarchy-reminder", "show", "--json"); err != nil {
		return nil, err
	}
	rows := []Row{}
	zone, shown := timeZone(h), "15:04"
	if twelveHours(h) {
		shown = "3:04 PM"
	}
	for _, r := range all.Reminders {
		at := time.Unix(int64(r.At), 0).In(zone)
		// In whole minutes, as it was set, it changes no more often than somebody would look.
		rows = append(rows, Row{"unit": r.Unit, "message": r.Label, "left": math.Ceil(r.Left/60) * 60, "at": r.At * 1000, "clock": at.Format(shown)})
	}
	return rows, nil
}

// twelveHours is whether the clock of the bar has a morning and an afternoon.
func twelveHours(h *Host) bool {
	format, _ := h.Value("bar.clock")
	text, _ := format.(string)
	return strings.Contains(strings.ToUpper(text), "AP")
}

// addReminder sets one for a time as somebody types it.
func addReminder(h *Host, a Args) (string, error) {
	minutes, err := untilReminder(h, a.Text("time"))
	if err != nil {
		return "", About("time", err)
	}
	run := []string{strconv.Itoa(minutes)}
	if message := a.Text("message"); message != "" {
		run = append(run, message)
	}
	return "", h.Run("omarchy-reminder", run...)
}

// thatReminder is which of them is meant. One that was canceled and is there again has another unit, and may come up
// to a minute later.
func thatReminder(all []Row, a Args) (int, error) {
	i := slices.IndexFunc(all, func(r Row) bool { return r["unit"] == a.Text("unit") })
	if message := a.Text("message"); i < 0 && message != "" {
		i = slices.IndexFunc(all, func(r Row) bool {
			return r["message"] == message && math.Abs(r.Number("at")-a.Number("at")) <= 61_000
		})
	}
	if i < 0 {
		return 0, errors.New("that reminder is no longer there")
	}
	return i, nil
}

// cancelReminder ends one. Omarchy itself can only end all of them.
func cancelReminder(h *Host, a Args) (string, error) {
	unit := a.Text("unit")
	if !reminderUnit.MatchString(unit) {
		return "", errors.New("that is not a reminder")
	}
	if a.Text("message") != "" {
		all, err := reminders(h)
		if err != nil {
			return "", err
		}
		i, err := thatReminder(all, a)
		if err != nil {
			return "", err
		}
		unit = all[i].Text("unit")
	}
	if err := h.Run("systemctl", "--user", "stop", unit+".timer"); err != nil {
		return "", err
	}
	_ = os.Remove(h.Path(filepath.Join(os.Getenv("XDG_RUNTIME_DIR"), "omarchy-reminders", unit+".message")))
	// The bar shows that there are some. Without it there is nothing to tell.
	_ = h.Run("omarchy-shell", "-q", "omarchy.indicators", "refresh")
	return "", nil
}
