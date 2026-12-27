package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var workspacesPage = Page{
	Slug: "workspaces", Group: Desktop, Label: "Workspaces",
	About: "The windows on each workspace, and how to switch between them.",
	Sections: []Section{
		{"All workspaces", []Item{
			note(keepOpen),
			note(keepOpenOn),
			list(rows.Workspaces, "No workspaces", "workspaces.rules", "displays.connected", "workspaces.open").switches("Workspace", "Keep open"),
		}},
		{"Switching workspaces", []Item{
			set("workspaces.swipe", "Three-finger swipe", "Swipe with three fingers on the touchpad to switch workspaces."),
			set("workspaces.back_and_forth", "Return to the previous workspace", "Selecting the current workspace again takes you back to the previous one."),
			set("workspaces.move_pointer", "Move the pointer along", "To the window that was last active on the workspace."),
		}},
		{"Related", []Item{
			link("displays"),
			link("windows"),
		}},
	},
}
