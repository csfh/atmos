package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var hooksPage = Page{
	Slug: "hooks", Group: Apps, Label: "Hooks",
	About: "Scripts that Omarchy runs on certain events.",
	Sections: []Section{
		{"Hook scripts", []Item{
			run("hooks.add", "Add a script", "Runs a Bash script when something happens.", "Choose an event").each("event", rows.Happens, "theme-set", "font-set", "post-boot", "post-update", "battery-low", "pre-refresh-pacman").opens(),
			run("hooks.open_folder", "Scripts folder", "Each event has a folder in `~/.config/omarchy/hooks`.", "Open"),
			list(rows.Hooks, "No scripts", "hooks.scripts").find("scripts").switches("Script", "Runs"),
		}},
	},
}
