package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var keybindingsPage = Page{
	Slug: "keybindings", Group: Input, Label: "Keybindings",
	About: "Every keyboard shortcut on this desktop.",
	Sections: []Section{
		{"Desktop shortcuts", []Item{
			run("keys.add_shortcut", "Add a shortcut", "Runs a command. Shortcuts you add are listed first.", "Add").fields(field("keys", "Keys").example("Super + Shift + R"), field("name", "Name").example("System monitor"), field("command", "Command").long().example("xdg-terminal-exec -e btop")),
			note(byKeys),
			list(rows.Shortcuts, "No shortcuts", "keys.shortcuts").find("all shortcuts").holds("desktop shortcuts"),
		}},
		{"Atmos shortcuts", []Item{
			fixedList("window", rows.InWindow).along("keys.shortcuts"),
		}},
	},
}
