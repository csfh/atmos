package pages

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/charts"
)

// toldWith is what else tells whether a setting is of use, where the setting doesn't say so itself. It may be on
// another page.
var toldWith = map[string][]string{
	"capture.recording": {"capture.recording_time"},
	// How many threads there are says what a full load is.
	"system.load":                 {"cpu.threads"},
	"appearance.wallpaper_intros": {"windows.animations"},
	"apps.installed":              {"dock.pinned"},
	// The same in one word, for the diagnostic report.
	"system.channels": {"system.channel"},
	// Of the buttons on its page.
	"power.profile":           {"idle.suspend", "power.hibernation", "power.firmware_settings"},
	"capture.recording_sound": {"audio.microphone_muted", "audio.microphone_volume"},
}

// Metrics are what a page is made from.
func (p Page) Metrics() []string {
	var all []string
	for item := range p.items {
		all = append(all, item.metrics...)
		for _, name := range item.metrics {
			all = append(all, toldWith[name]...)
			if slices.Contains(ofTouchpads, name) {
				all = append(all, "input.devices")
			}
		}
		if item.list != nil && len(item.list.Orders) > 0 {
			all = append(all, turnedLists)
		}
		for _, b := range item.buttons() {
			if b.count != nil {
				all = append(all, b.count.table)
			}
		}
	}
	if p.Charts() != nil {
		all = append(all, charts.Setting)
	}
	slices.Sort(all)
	return slices.Compact(all)
}
