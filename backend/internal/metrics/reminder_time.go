package metrics

import (
	"errors"
	"math"
	"regexp"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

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
