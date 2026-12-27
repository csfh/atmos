package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var bluetoothPage = Page{
	Slug: "bluetooth", Group: Devices, Label: "Bluetooth",
	About: "Pair and connect Bluetooth devices.",
	Sections: []Section{
		{"Bluetooth adapter", []Item{
			set("bluetooth.powered", "Bluetooth", ""),
		}},
		{"Paired devices", []Item{
			list(rows.Paired, "No paired devices", "bluetooth.devices"),
		}},
		{"Nearby devices", []Item{
			run("bluetooth.scan", "Scan for devices", "Put the device in pairing mode first.", "Scan"),
			list(rows.Nearby, "No new devices nearby", "bluetooth.nearby"),
		}},
		{"Related", []Item{
			link("sound"),
			link("network"),
		}},
	},
}
