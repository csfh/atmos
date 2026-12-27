package metrics

import (
	"encoding/json"
	"math"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Choice{
		// The calendar that opens from the clock can begin with any day.
		Name: "bar.week_start", Options: weekStarts, Others: true, On: configFile, Keep: NoHistory,
		Read: weekStart,
		Write: func(h *Host, day string) error {
			if day == weekStarts[0] {
				day = ""
			}
			return h.Run("omarchy-bar", "set", barClock, "weekStartDay", day)
		},
	})
}

// weekStarts are the days that weeks begin with somewhere, after what goes by the formats in use.
var weekStarts = []string{"automatic", "monday", "saturday", "sunday"}

// weekStart is the day that the calendar begins with. As Omarchy does, it takes a number, three letters or a
// whole name for one, and whatever else is there for none.
func weekStart(h *Host) (string, error) {
	clock, err := clockOnBar(h)
	if err != nil {
		return "", err
	}
	var is any
	_ = json.Unmarshal(clock.Settings["weekStartDay"], &is)
	day := -1
	switch is := is.(type) {
	case float64:
		day = int(math.Round(is))
	case string:
		is = strings.ToLower(strings.TrimSpace(is))
		for d := time.Sunday; d <= time.Saturday; d++ {
			if name := strings.ToLower(d.String()); is == name || is == name[:3] {
				return name, nil
			}
		}
		n, err := strconv.Atoi(is)
		if err != nil {
			return weekStarts[0], nil
		}
		day = n
	default:
		return weekStarts[0], nil
	}
	return strings.ToLower(time.Weekday(((day % 7) + 7) % 7).String()), nil
}
