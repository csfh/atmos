package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var driversPage = Page{
	Slug: "drivers", Group: Devices, Label: "Drivers",
	About: "Graphics drivers and firmware updates.",
	Sections: []Section{
		{"Graphics drivers", []Item{
			list(rows.GraphicsDrivers, "No graphics card", "hardware.graphics").values("Graphics card", "Driver"),
			set("drivers.mesa", "Mesa version", "Draws 3D graphics on AMD and Intel cards."),
		}},
		{"Firmware updates", []Item{
			run("drivers.update_firmware", "Update firmware", "Checks for new firmware and installs it. Opens in a terminal window.", "Update"),
			// Only what has an update is listed, whatever else could have one.
			list(rows.Firmware, "No firmware updates available", "drivers.firmware").values("Device", "Version"),
		}},
		{"Related", []Item{
			link("hardware"),
			link("graphics"),
		}},
	},
}
