package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var graphicsPage = Page{
	Slug: "graphics", Group: Devices, Label: "Graphics",
	About: "Speed, power, fans, and memory of your graphics cards.",
	Sections: []Section{
		{"Graphics card settings", []Item{
			note("A change asks for your password, and stays after a restart."),
			list(rows.GraphicsControls, "No graphics card with settings", "graphics.controls"),
		}},
		{"Shared memory", []Item{
			set("graphics.memory_limit", "Shared memory limit", "For built-in graphics. Asks for your password. Applies after a restart."),
		}},
		{"Desktop", []Item{
			set("graphics.desktop_card", "Card that draws the desktop", ""),
		}},
		{"Related", []Item{
			link("film"),
			link("hardware"),
			link("drivers"),
		}},
	},
}
