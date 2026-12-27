package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var monitorPage = Page{
	Slug: "monitor", Group: Overview, Label: "Monitor",
	About: "Load, memory, traffic, and temperatures, live and over time.",
	Sections: []Section{
		{"Current usage", []Item{
			draw(vitals, "cpu.usage", "system.load", "memory.usage", "memory.used", "memory.total", "system.uptime", "system.restart_needed", "hardware.threads", "battery.charge", "battery.state", "battery.time_left"),
		}},
		{"Processor threads", []Item{
			draw(threads, "cpu.thread.usage", "cpu.usage", "cpu.frequency"),
		}},
		{"Memory", []Item{
			draw(memory, "memory.used", "memory.usage", "memory.free", "memory.swap_used", "memory.swap_total"),
		}},
		{"Usage history", []Item{
			draw(span),
			note("Lines show the average. The lighter area reaches up to the highest value."),
			chart("cpu.usage", "Processor usage"),
			chart("system.load", "System load"),
			chart("memory.usage", "Memory in use"),
			chart("network.received", "Download speed"),
			chart("network.sent", "Upload speed"),
			chart("disk.read", "Disk read speed"),
			chart("disk.written", "Disk write speed"),
			chart("gpu.usage", "Graphics usage"),
			chart("gpu.power", "Graphics power"),
			chart("sensors.temperature", "Temperatures"),
			chart("sensors.fans", "Fans"),
			chart("battery.charge", "Battery level"),
		}},
		{"Busiest programs", []Item{
			note(fullThread),
			list(rows.Processes, "Nothing is running", "system.processes").find("programs").orders("Processor", "Memory").amounts("Program", "Processor", "Memory").restless(),
		}},
		{"Temperature sensors", []Item{
			list(rows.Temperatures, "No temperature sensors", "sensors.temperature", "sensors.limits").find("sensors").orders("Sensor", "Temperature").amounts("Sensor", "Temperature", "Limit").restless(),
		}},
		{"Fan speeds", []Item{
			list(rows.Fans, "No fans", "sensors.fans"),
		}},
		{"Graphics memory in use", []Item{
			list(rows.GraphicsMemory, "No graphics card reports this", "gpu.memory_used", "hardware.graphics"),
		}},
		{"History recording", []Item{
			set("history.collecting", "Record history in the background",
				"Keeps recording while Atmos is closed. Turning this off leaves a gap in the charts."),
		}},
		{"Related", []Item{
			link("sentinel"),
			link("hardware"),
			link("disks"),
		}},
	},
}
