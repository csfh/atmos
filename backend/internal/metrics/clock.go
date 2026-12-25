package metrics

import (
	"encoding/json"
	"math"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const barClock = "omarchy.clock"

// barSections are the parts of the bar, in the order that Omarchy looks through them.
var barSections = []string{"left", "centerBegin", "center", "centerEnd", "right", "tray"}

// clockFormats are those that Omarchy's own menu offers, by what the bar's clock calls the setting.
// One on a side has room for a few short lines. The first of each is what a clock without one uses.
var clockFormats = map[string][]string{
	"format": {
		"dddd HH:mm", "dddd h:mm AP", "dddd HH:mm:ss", "dddd h:mm:ss AP", "HH:mm", "h:mm AP",
		"ddd d MMM HH:mm", "ddd d MMM h:mm AP", "d MMMM 'W'ww yyyy", "yyyy-MM-dd HH:mm",
	},
	"verticalFormat": {"HH\n—\nmm", "h\n—\nmm\nAP", "dd\nMMM\n'W'ww\n''yy", "HH\nmm"},
}

func init() {
	for name, key := range map[string]string{"bar.clock": "format", "bar.clock_side": "verticalFormat"} {
		Register(Choice{
			Name: name, On: configFile, Keep: NoHistory, Others: true, // anyone can write their own
			Find: func(h *Host) ([]Option, error) {
				now, err := clockFormat(h, key)
				return clockOptions(key, now), err
			},
			Read:  func(h *Host) (string, error) { return clockFormat(h, key) },
			Write: func(h *Host, format string) error { return h.Run("omarchy-bar", "set", barClock, key, format) },
		})
	}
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

// clockOnBar is the first clock on the bar, in the order that Omarchy looks for it.
func clockOnBar(h *Host) (placed, error) {
	there, err := onBar(h)
	if err != nil {
		return placed{}, err
	}
	i := slices.IndexFunc(there, func(w placed) bool { return w.ID == barClock })
	if i < 0 {
		return placed{}, Absent("the bar has no clock")
	}
	return there[i], nil
}

// clockFormat reads how the clock on the bar tells the time.
func clockFormat(h *Host, key string) (string, error) {
	clock, err := clockOnBar(h)
	if err != nil {
		return "", err
	}
	var format string
	if _ = json.Unmarshal(clock.Settings[key], &format); format != "" {
		return format, nil
	}
	return clockFormats[key][0], nil
}

// clockOptions offers the format in use too, if it is one that somebody wrote.
func clockOptions(key, now string) []Option {
	var options []Option
	for _, format := range clockFormats[key] {
		options = append(options, Option{Value: format, Label: clockExample(format)})
	}
	if now == "" || slices.Contains(clockFormats[key], now) {
		return options
	}
	own := Option{Value: now, Label: clockExample(now)}
	// Two that look the same couldn't be told apart.
	if at := slices.IndexFunc(options, func(o Option) bool { return o.Label == own.Label }); at >= 0 {
		options[at] = own
		return options
	}
	return append(options, own)
}

// clockPart is a word in quotes or one of the parts that Qt knows, the longest first.
var clockPart = regexp.MustCompile(`''|'(?:''|[^'])*(?:'|$)|d{1,4}|M{1,4}|yyyy|yy|hh?|HH?|mm?|ss?|zzz|z|AP|ap|A|a|t`)

// clockExample is what a format makes of the moment that Omarchy's menu shows: Sunday, May 3 2026
// at 14:30:05, in week 18.
func clockExample(format string) string {
	parts := map[string]string{
		"d": "3", "dd": "03", "ddd": "Sun", "dddd": "Sunday", "M": "5", "MM": "05", "MMM": "May", "MMMM": "May",
		"yy": "26", "yyyy": "2026", "h": "14", "hh": "14", "H": "14", "HH": "14", "m": "30", "mm": "30",
		"s": "5", "ss": "05", "z": "0", "zzz": "000", "AP": "PM", "A": "PM", "ap": "pm", "a": "pm", "t": "UTC",
	}
	// The week is Omarchy's own addition, which it puts in before Qt sees the rest.
	format = strings.ReplaceAll(format, "ww", "18")
	for _, part := range clockPart.FindAllString(format, -1) {
		if strings.EqualFold(part, "ap") || strings.EqualFold(part, "a") {
			parts["h"], parts["hh"] = "2", "02"
		}
	}
	text := clockPart.ReplaceAllStringFunc(format, func(part string) string {
		if part == "''" {
			return "'"
		}
		if part[0] == '\'' {
			return strings.ReplaceAll(strings.TrimSuffix(part[1:], "'"), "''", "'")
		}
		return parts[part]
	})
	return strings.Join(strings.Fields(text), " ")
}
