package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var hardwarePage = Page{
	Slug: "hardware", Group: Devices, Label: "Hardware",
	About: "Processor, memory, graphics, and other parts of this machine.",
	Sections: []Section{
		{"", []Item{
			draw(thisMachine, "hardware.form", "hardware.model", "system.kernel", "system.hostname"),
		}},
		{"Main components", []Item{
			set("hardware.processor", "Processor", ""),
			set("hardware.threads", "Processor cores", ""),
			set("memory.total", "Memory", "Without what the firmware and graphics reserve."),
			set("hardware.mainboard", "Mainboard", ""),
			set("hardware.bios", "Firmware", ""),
			set("hardware.controller", "Embedded controller", "Runs the keyboard, the battery, and the fans."),
			set("hardware.npu", "Neural processor", "Runs AI models with little power."),
		}},
		{"Graphics cards", []Item{
			list(rows.Graphics, "No graphics card", "hardware.graphics"),
		}},
		{"Memory modules", []Item{
			list(rows.Memory, "No memory modules", "hardware.memory"),
		}},
		{"USB devices", []Item{
			note("A change asks for your password."),
			list(rows.Usb, "No USB devices with settings", "hardware.usb"),
		}},
		{"Thunderbolt devices", []Item{
			list(rows.Thunderbolt, "No Thunderbolt device", "hardware.thunderbolt"),
		}},
		{"Related", []Item{
			link("monitor"),
			link("graphics"),
			link("drivers"),
			link("disks"),
			link("system"),
		}},
	},
}
