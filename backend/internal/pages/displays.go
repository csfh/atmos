package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var displaysPage = Page{
	Slug: "displays", Group: Desktop, Label: "Displays",
	About: "Resolution, scale, brightness, and night light.",
	Sections: []Section{
		{"Connected displays", []Item{
			// The list below reads what it shows.
			draw(arrangement),
			list(rows.Displays, "No display was found", "displays.connected", "displays.light").cards(),
			run("displays.identify", "Identify displays", "Shows each display's name on it.", "Identify"),
			note("Changes are undone by themselves unless you keep them, in case the screen goes dark."),
		}},
		{"Brightness and night light", []Item{
			set("displays.brightness", "Brightness", ""),
			set("displays.night_light", "Night light", "Warms the screen to ease your eyes in the evening."),
			set("displays.night_light_schedule", "Night light schedule", "Turns night light on and off at the same time every day."),
			set("displays.night_light_temperature", "Color temperature", "Lower values are warmer."),
		}},
		{"Display hardware", []Item{
			note("The same settings as in the menu of the display, sent to it through the cable."),
			list(rows.DisplayControls, "No display that takes settings from the machine", "displays.controls"),
		}},
		{"Related", []Item{
			link("workspaces"),
			link("film"),
		}},
	},
}
