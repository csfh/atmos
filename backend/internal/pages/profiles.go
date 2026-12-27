package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var profilesPage = Page{
	Slug: "profiles", Group: Desktop, Label: "Profiles",
	About: "Saved sets of settings you can switch between.",
	Sections: []Section{
		{"Saved profiles", []Item{
			run("profiles.save", "Save the current settings", "Creates a profile from your appearance, windows, bar, input, idle, and default app settings.", "Save").fields(field("name", "Name").example("Work")),
			list(rows.Profiles(wouldChange), "No profiles yet", "profiles.saved"),
			note("Profiles don't include settings that need your password, such as the firewall."),
		}},
		{"Related", []Item{
			link("omafile"),
		}},
	},
}
