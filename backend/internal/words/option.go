package words

import "strings"

// options are the names of those that aren't called like their value.
var options = map[string]map[string]string{
	"power.profile": {"power-saver": "Saver"},
	"input.caps_lock": {
		"omarchy": "Compose, Shift for caps", "caps": "Caps Lock", "escape": "Escape", "ctrl": "Control",
	},
	"windows.corners":           {"theme": "Match theme"},
	"bar.weather_units":         {"metric": "Celsius", "imperial": "Fahrenheit"},
	"bar.background":            {"none": "Clear", "opaque": "Solid"},
	"dock.background":           {"auto": "Automatic", "none": "Clear"},
	"dock.visibility":           {"first-app": "Until a window opens", "hidden": "Only when pointed at", "off": "Never"},
	"capture.screenshot_format": {"webp": "WebP"},
	"capture.recording_sound":   {"both": "Desktop and microphone"},
	"capture.recording_webcam":  {"none": "Off"},
	"capture.recording_format":  {"webm": "WebM"},
}

// Option is the name of an option that is always the same.
func Option(metric, value string) string {
	if name, ok := options[metric][value]; ok {
		return name
	}
	if metric == "capture.screenshot_format" || metric == "capture.recording_format" {
		return strings.ToUpper(value)
	}
	return Titled(value)
}
