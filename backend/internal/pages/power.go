package pages

var powerPage = Page{
	Slug: "power", Group: Devices, Label: "Power",
	About: "Power profile, battery, and shutting down.",
	Sections: []Section{
		{"Performance", []Item{
			set("power.profile", "Power profile", "Balances speed and power use."),
			set("power.boost", "Processor boost", "Faster, but warmer and louder. Asks for your password."),
		}},
		{"Battery", []Item{
			set("battery.charge", "Battery level", ""),
			set("battery.state", "Charging status", ""),
			set("battery.time_left", "Time remaining", ""),
			set("battery.charge_limit", "Limit charging", "Stops charging before the battery is full, which extends its life."),
		}},
		{"Lock, suspend, and shut down", []Item{
			run("power.lock", "Lock", "Locks the screen. Your programs keep running.", "Lock"),
			run("power.suspend", "Suspend", "Puts the machine to sleep. Your programs stay open.", "Suspend"),
			run("power.hibernate", "Hibernate", "Turns the machine off. Your programs are open again when you start it.", "Hibernate"),
			run("power.log_out", "Log out", "Closes your programs. The machine stays on.", "Log out").confirm(closes),
			run("power.restart", "Restart", "Closes your programs, and starts the machine again.", "Restart").confirm(closes),
			run("power.firmware", "Restart into firmware settings", "Opens the BIOS or UEFI settings when the machine starts again.", "Restart").confirm(closes),
			run("power.shut_down", "Shut down", "Closes your programs, and turns the machine off.", "Shut down").confirm(closes),
		}},
		{"Hibernation", []Item{
			with("power.hibernation_space", "Reserved disk space", "Hibernating saves your memory here while the machine is off.",
				whileSome(run("power.remove_hibernation", "Remove hibernation", "", "Remove").confirm("Frees the reserved disk space. The machine can't hibernate until you set it up again. Opens in a terminal window."))),
		}},
		{"Power button", []Item{
			set("power.light", "Power light", "Asks for your password."),
		}},
		{"Related", []Item{
			link("idle"),
		}},
	},
}
