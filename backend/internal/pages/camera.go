package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var cameraPage = Page{
	Slug: "camera", Group: Devices, Label: "Camera",
	About: "Zoom, focus, exposure, and color of your webcams.",
	Sections: []Section{
		{"Webcams", []Item{
			set("camera.connected", "Connected webcam", ""),
		}},
		{"Picture", []Item{
			note("A webcam forgets its settings when it is unplugged. Atmos sets them again when it is back."),
			list(rows.Webcams, "This webcam has no settings", "camera.controls"),
		}},
		{"Related", []Item{
			link("capture"),
		}},
	},
}
