package pages

import (
	"github.com/csfh/atmos/backend/internal/machine"
)

const (
	acrossOnly  = "Only used when the bar is at the top or bottom."
	uprightOnly = "Only used when the bar is on the left or right."
)

// toggles are settings that have no effect until this toggle is on or off, and what to do first.
var toggles = map[string]struct {
	other string
	while bool
	first string
}{
	"windows.blur_size":                {"windows.blur", false, "Turn on Blur to change this."},
	"windows.blur_style":               {"windows.blur", false, "Turn on Blur to change this."},
	"windows.wobble":                   {"windows.animations", false, "Turn on Animations to change this."},
	"windows.motion_blur":              {"windows.animations", false, "Turn on Animations to change this."},
	"idle.screensaver":                 {"idle.screensaver_enabled", false, "Turn on Screensaver to change this."},
	"displays.night_light_temperature": {"displays.night_light", false, "Turn on Night light to change this."},
	"windows.gaps_in":                  {"windows.no_gaps", true, "Turn off Remove gaps and borders to change this."},
	"windows.gaps_out":                 {"windows.no_gaps", true, "Turn off Remove gaps and borders to change this."},
	"windows.border":                   {"windows.no_gaps", true, "Turn off Remove gaps and borders to change this."},
}

// waitsFor is what to do first, for a setting that has no effect as others are now, or nothing.
func waitsFor(m machine.Machine, setting string) string {
	if t, ok := toggles[setting]; ok && m.Is(t.other, t.while) {
		return t.first
	}
	switch setting {
	case "input.scroll_button":
		if with, known := m.Text("input.scroll_method"); known && with != "on_button_down" {
			return "Only used when you scroll while a button is held."
		}
	case "bar.height":
		if barUpright(m) {
			return acrossOnly
		}
	case "bar.width":
		if barAcross(m) {
			return uprightOnly
		}
	}
	return ""
}

func barUpright(m machine.Machine) bool { return m.Is("bar.position", "left", "right") }
func barAcross(m machine.Machine) bool  { return m.Is("bar.position", "top", "bottom") }
