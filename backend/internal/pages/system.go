package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var systemPage = Page{
	Slug: "system", Group: Admin, Label: "System",
	About: "Hostname, time, region, and updates.",
	Sections: []Section{
		{"About this machine", []Item{
			set("system.hostname", "Hostname", "The name of this machine on the network. Asks for your password."),
			set("system.omarchy", "Omarchy version", ""),
			set("system.kernel", "Kernel version", ""),
			set("system.uptime", "Uptime", ""),
		}},
		{"Time and region", []Item{
			set("system.timezone", "Time zone", "Asks for your password."),
			set("system.network_time", "Set the time automatically", "Asks for your password."),
			with("system.clock", "Clock", "Compared with internet time.",
				whileNone(run("system.synchronize_clock", "Synchronize the clock", "", "Synchronize"))),
			set("system.language", "Language", "Used by newly opened apps, but not by Atmos."),
			set(
				"system.formats",
				"Date and number format",
				"Also sets currency, units, and paper size for newly opened apps.",
			),
		}},
		{"Updates", []Item{
			run("system.update", "Update now", "Updates Omarchy and every package. Opens in a terminal window.", "Update").counts("software.updates", rows.Waiting),
			set("system.automatic_updates", "Update automatically", "Updates at night, or later if the machine was off, and creates a snapshot first. Asks for your password only once."),
			set("system.update_reminder", "Notify me about updates", "Checks for updates once a day."),
			with("system.restart_needed", "Restart needed", "",
				whileSome(run("power.restart", "Restart now", "", "Restart").confirm(closes))),
		}},
		{"Update channel", []Item{
			note("Which releases of Omarchy this machine gets."),
			list(rows.Channels, "No update channels", "system.channels"),
		}},
		{"Snapshots", []Item{
			run("system.snapshot", "Create a snapshot", "Saves the system as it is now, in case an update goes wrong. Opens in a terminal window.", "Create"),
			run("system.restore_snapshot", "Restore a snapshot", "Returns the system to a snapshot that you choose. Opens in a terminal window.", "Restore"),
			set("startup.snapshots", "Keep this many snapshots", "The oldest are deleted when there are more. Asks for your password."),
		}},
		{"Startup", []Item{
			set("startup.kernel", "Kernel to start", "Asks for your password. Changes apply after a restart."),
			set("startup.menu_time", "Show the boot menu for", "To choose a kernel or a snapshot. Asks for your password."),
		}},
		{"Related", []Item{
			link("hardware"),
			link("software"),
			link("diagnostics"),
		}},
	},
}
