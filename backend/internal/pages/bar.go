package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var barPage = Page{
	Slug: "bar", Group: Desktop, Label: "Bar",
	About: "The bar, its clock and widgets, and the dock.",
	Sections: []Section{
		{"Preview", []Item{
			draw(desktop, desktopMetrics...),
		}},
		{"Position and size", []Item{
			set("bar.visible", "Show the bar", ""),
			set("bar.position", "Position", ""),
			set("bar.background", "Background", "How much of the wallpaper shows through."),
			set("bar.height", "Height", "Used when the bar is at the top or bottom."),
			set("bar.width", "Width", "Used when the bar is on the left or right."),
		}},
		{"Clock", []Item{
			set("bar.clock", "Clock format", "Examples for a Sunday in May at 2:30 in the afternoon."),
			set("bar.clock_side", "Clock format on a side bar", "Used when the bar is on the left or right."),
			set("bar.week_start", "First day of the week", "In the clock's calendar. Automatic follows your date format."),
		}},
		{"Weather", []Item{
			set("bar.weather_location", "Weather location", "A city. Leave this empty to detect it from your internet connection."),
			set("bar.weather_units", "Weather units", "Automatic uses what is common in the country."),
		}},
		{"Dock", []Item{
			set("dock.visibility", "Show the dock", "A hidden dock appears when you point at its edge."),
			set("dock.position", "Dock position", ""),
			set("dock.background", "Dock background", "Automatic is clear until a window opens, then glassy."),
		}},
		{"Apps in the dock", []Item{
			note(moveApps),
			list(rows.Docked, "No apps in the dock", "dock.pinned", "apps.installed", "dock.apps"),
		}},
		{"Widgets on the bar", []Item{
			run("bar.add_plugin", "Add a plugin", "Adds a widget by its Git address. Opens in a terminal window.", "Add"),
			run("bar.update_plugins", "Update added plugins", "Shows what changes before you confirm. Opens in a terminal window.", "Update"),
			note("Drag a widget along the bar to move it. Dragging it off the bar removes it and its settings."),
			list(rows.Widgets, "No widgets", "bar.widgets").find("widgets").switches("Widget", "On the bar"),
		}},
		{"Troubleshooting", []Item{
			run("bar.restart", "Restart the bar and dock", "Also restarts notifications and the wallpaper. Your programs keep running.", "Restart"),
		}},
	},
}
