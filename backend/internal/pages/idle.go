package pages

var idlePage = Page{
	Slug: "idle", Group: Devices, Label: "Idle",
	About: "Screen dimming, screensaver, locking, and suspending.",
	Sections: []Section{
		{"When the machine is idle", []Item{
			set("idle.stay_awake", "Stay awake", "Prevents dimming, locking, and suspending while this is on."),
			set("idle.dim", "Dim the screen after", "The brightness is restored when you return."),
			set("idle.screensaver_enabled", "Screensaver", ""),
			set("idle.screensaver", "Start the screensaver after", "Counted from your last use of the machine."),
			set("idle.lock", "Lock the screen after", "The screen is also locked before suspending."),
			set("idle.suspend", "Suspend after", "Waits while an app keeps the machine awake."),
		}},
		{"Screensaver", []Item{
			run("idle.show_screensaver", "Start the screensaver now", "Fills every display, also while Screensaver is off.", "Start"),
			with("idle.screensaver_text", "Screensaver text", "Opens in your editor.",
				always(run("idle.edit_screensaver", "Edit the screensaver text", "", "Edit")),
				whileSome(run("idle.restore_screensaver", "Restore the Omarchy logo", "", "Restore").confirm("Your text goes to the trash."))),
			run("idle.draw_screensaver", "Make the text from a picture", "Takes a PNG or SVG. A custom text goes to the trash.", "Choose").opens("png", "svg"),
		}},
		{"System menu", []Item{
			set("idle.suspend_in_menu", "Show Suspend in the system menu", "Adds Suspend to Omarchy's system menu."),
		}},
		{"Related", []Item{
			link("power"),
		}},
	},
}
