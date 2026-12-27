package pages

var homePage = Page{
	Slug: "home", Group: Overview, Label: "Home",
	About: "This machine at a glance, and the settings you change most.",
	Sections: []Section{
		{"This machine", []Item{
			draw(overview, "cpu.usage", "system.load", "memory.usage", "memory.used", "memory.total", "system.uptime", "system.restart_needed", "hardware.threads", "battery.charge", "battery.state", "battery.time_left", "disks.mounted"),
			draw(wellness, "diagnostics.problems"),
		}},
		{"Quick settings", []Item{
			draw(quick, "appearance.dark", "displays.night_light", "notifications.do_not_disturb", "network.wifi", "bluetooth.powered", "audio.muted", "network.wifi_name", "bluetooth.devices"),
		}},
		{"Favorites", []Item{
			draw(favorites),
		}},
	},
}
