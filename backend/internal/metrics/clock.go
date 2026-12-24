package metrics

import (
	"encoding/json"
	"fmt"
	"regexp"
	"slices"
	"strings"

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
}

// clockFormat reads a setting of the first clock on the bar, in the order that Omarchy looks for it.
func clockFormat(h *Host, key string) (string, error) {
	var file struct {
		Bar struct {
			Layout map[string]json.RawMessage
		}
	}
	text, err := h.Text(h.Home(shellConfig))
	if err == nil && strings.TrimSpace(text) == "" {
		text, err = h.Text(shellDefaults)
	}
	if err != nil {
		return "", err
	}
	if err := json.Unmarshal([]byte(text), &file); err != nil {
		return "", fmt.Errorf("~/%s: %w", shellConfig, err)
	}
	for _, section := range barSections {
		var widgets []json.RawMessage
		_ = json.Unmarshal(file.Bar.Layout[section], &widgets)
		for _, widget := range widgets {
			var id string
			var has map[string]any
			if json.Unmarshal(widget, &id) != nil && json.Unmarshal(widget, &has) == nil {
				id, _ = has["id"].(string)
			}
			if id != barClock {
				continue
			}
			if format, _ := has[key].(string); format != "" {
				return format, nil
			}
			return clockFormats[key][0], nil
		}
	}
	return "", Absent("the bar has no clock")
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
