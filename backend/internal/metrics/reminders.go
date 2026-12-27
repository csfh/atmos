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
			message := all[i]["message"].(string)
			again := Args{"time": fmt.Sprintf("@%.0f", all[i]["at"].(float64)/1000), "message": message}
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

// untilReminder is how many minutes there are until "30", "1 h 20 min", "14:30" or "2:30 pm". One that was canceled
// comes back for its own time, which is "@" and the seconds, as date takes it.
func untilReminder(h *Host, typed string) (int, error) {
	typed = strings.ToLower(strings.Join(strings.Fields(typed), ""))
	if second, known := strings.CutPrefix(typed, "@"); known {
		at, err := strconv.ParseInt(second, 10, 64)
		if err != nil {
			return 0, errors.New("the time isn't one")
		}
		minutes := wholeMinutes(time.Unix(at, 0).Sub(h.Now))
		if minutes < 1 {
			return 0, errors.New("the time of that reminder is over")
		}
		return minutes, nil
	}
	if clocks := clockTimes(typed, twelveHours(h)); len(clocks) > 0 {
		return untilNext(h.Now.In(timeZone(h)), clocks), nil
	}
	left, err := timeSpan(typed)
	switch minutes := wholeMinutes(left); {
	case err != nil:
		return 0, errors.New("the time has to look like 30 min, 1 h 20 min, or 14:30")
	case minutes < 1:
		return 0, errors.New("the time has to be at least 1 min")
	case minutes > longestReminder:
		return 0, errors.New("the time can be up to 24 h")
	default:
		return minutes, nil
	}
}

// clockTimes are the times of the day that can be meant. On a clock of twelve hours "2:30" may be in the afternoon
// too, and "02:30" isn't.
func clockTimes(typed string, twelve bool) []time.Time {
	for _, half := range []string{"3:04pm", "3pm"} {
		if clock, err := time.Parse(half, typed); err == nil {
			return []time.Time{clock}
		}
	}
	clock, err := time.Parse("15:04", typed)
	if err != nil {
		return nil
	}
	if twelve && clock.Hour() >= 1 && clock.Hour() <= 12 && typed[0] != '0' {
		return []time.Time{clock, clock.Add(12 * time.Hour)}
	}
	return []time.Time{clock}
}

// unitWord is a unit of time as somebody writes it, by its first letter.
var unitWord = regexp.MustCompile(`(h)(?:ours?|rs?)|(m)(?:inutes?|ins?)|(s)(?:econds?|ecs?)`)

// timeSpan reads "30", "90s", "1.5hours" or "1h20". What has no unit is in minutes, or the rest of one.
func timeSpan(typed string) (time.Duration, error) {
	text := unitWord.ReplaceAllString(strings.ReplaceAll(typed, ",", "."), "$1$2$3")
	if last := len(text) - 1; last >= 0 && text[last] >= '0' && text[last] <= '9' {
		rest := "m"
		if strings.Contains(text, "m") {
			rest = "s"
		}
		text += rest
	}
	return time.ParseDuration(text)
}

// wholeMinutes are what Omarchy counts in, rather a little late than early.
func wholeMinutes(d time.Duration) int {
	return int(math.Ceil(d.Minutes()))
}

// untilNext is how many minutes there are until the first of some times of the day.
func untilNext(now time.Time, clocks []time.Time) int {
	least := minutesUntil(now, clocks[0])
	for _, clock := range clocks[1:] {
		least = min(least, minutesUntil(now, clock))
	}
	return least
}

// minutesUntil the clock shows a time, which is tomorrow's once it was today.
func minutesUntil(now, clock time.Time) int {
	on := func(day int) time.Time {
		return time.Date(now.Year(), now.Month(), day, clock.Hour(), clock.Minute(), 0, 0, now.Location())
	}
	at := on(now.Day())
	if !at.After(now) {
		at = on(now.Day() + 1)
	}
	return wholeMinutes(at.Sub(now))
}

// thatReminder is which of them is meant. One that was canceled and is there again has another unit, and may come up
// to a minute later.
func thatReminder(all []Row, a Args) (int, error) {
	i := slices.IndexFunc(all, func(r Row) bool { return r["unit"] == a.Text("unit") })
	if message := a.Text("message"); i < 0 && message != "" {
		i = slices.IndexFunc(all, func(r Row) bool {
			return r["message"] == message && math.Abs(r["at"].(float64)-a.Number("at")) <= 61_000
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
		unit = all[i]["unit"].(string)
	}
	if err := h.Run("systemctl", "--user", "stop", unit+".timer"); err != nil {
		return "", err
	}
	_ = os.Remove(h.Path(filepath.Join(os.Getenv("XDG_RUNTIME_DIR"), "omarchy-reminders", unit+".message")))
	// The bar shows that there are some. Without it there is nothing to tell.
	_ = h.Run("omarchy-shell", "-q", "omarchy.indicators", "refresh")
	return "", nil
}
