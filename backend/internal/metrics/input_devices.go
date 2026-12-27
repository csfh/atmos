package metrics

import (
	"regexp"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "input.devices", On: Every(5 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("name"), TextColumn("kind")},
		Read:    inputDevices,
	})
}

func inputDevices(h *Host) ([]Row, error) {
	type device struct{ Address, Name string }
	var all struct{ Mice, Keyboards, Touch, Tablets []device }
	if err := h.Hyprland("devices", &all); err != nil {
		return nil, err
	}
	parts := map[string][]string{}
	for kind, devices := range map[string][]device{"Mouse": all.Mice, "Keyboard": all.Keyboards, "Touchscreen": all.Touch, "Tablet": all.Tablets} {
		for _, d := range devices {
			parts[kind] = append(parts[kind], d.Name)
		}
	}
	// The settings for touchpads are left out where there is none, so better no list than a wrong one.
	known, err := h.File("/proc/bus/input/devices")
	if err != nil {
		return nil, err
	}
	return wholeDevices(parts, touchpads(string(known))), nil
}

// noDevice is in the names of what types without being a keyboard or mouse that somebody has.
var noDevice = []string{"power-button", "sleep-button", "video-bus", "lid-switch", "virtual", "wmi-hotkeys", "hid-events"}

var numbered = regexp.MustCompile(`-\d+$`)

// wholeDevices puts together what Hyprland has as several, by kind: a mouse with side buttons is
// also a keyboard to it, and its media keys are one more. `x`, `x-1` and `x-keyboard` are all x.
func wholeDevices(parts map[string][]string, touchpads []string) []Row {
	there := map[string]bool{}
	for _, names := range parts {
		for _, name := range names {
			there[name] = true
		}
	}
	kinds := map[string]string{}
	for _, kind := range []string{"Keyboard", "Mouse", "Tablet", "Touchscreen"} {
		for _, part := range parts[kind] {
			name, itself := wholeDevice(part, there)
			// What has the plain name says best what it is. A mouse does so after its keys.
			if name != "" && (itself || kinds[name] == "") {
				kinds[name] = kind
			}
		}
	}
	for _, name := range touchpads {
		kinds[name] = "Touchpad"
	}
	var rows []Row
	for name, kind := range kinds {
		if kind == "Mouse" && strings.Contains(name, "touchpad") {
			kind = "Touchpad"
		}
		rows = append(rows, Row{"id": name, "name": deviceName(name), "kind": kind})
	}
	sortRows(rows, "kind", "name", "id")
	return rows
}

// wholeDevice is what something is a part of, and whether that is what it is itself. There is none for what nobody
// would call a device.
func wholeDevice(name string, there map[string]bool) (whole string, itself bool) {
	// `mx-master-3` has a number of its own.
	if rest := numbered.ReplaceAllString(name, ""); there[rest] {
		name = rest
	}
	itself = true
	for _, part := range []string{"-keyboard", "-mouse"} {
		if rest, ok := strings.CutSuffix(name, part); ok && there[rest] {
			name, itself = rest, false
		}
	}
	// Webcams and microphones have media keys, too.
	media := strings.HasSuffix(name, "-consumer-control") || strings.HasSuffix(name, "-system-control")
	if media || slices.ContainsFunc(noDevice, func(no string) bool { return strings.Contains(name, no) }) {
		return "", false
	}
	return name, itself
}

// deviceName writes `razer-razer-basilisk` and `drop-inc.-ctrl` as people do.
func deviceName(name string) string {
	var words []string
	for word := range strings.SplitSeq(name, "-") {
		plain := strings.Trim(word, ".,")
		again := len(words) > 0 && words[len(words)-1] == word
		if plain == "" || again || len(words) > 0 && slices.Contains([]string{"inc", "corp", "co", "ltd", "llc", "gmbh"}, plain) {
			continue
		}
		words = append(words, word)
	}
	return titled(strings.Join(words, " "))
}
