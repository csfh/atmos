package pages

var changesPage = Page{
	Slug: "changes", Group: Admin, Label: "Changes",
	About: "Everything changed in Atmos, and how to undo it.",
	Sections: []Section{
		{"Recent changes", []Item{
			list(changesMade, "No changes yet", "atmos.changes", "apps.installed").find("changes").filled("Settings you change appear here.").kept(),
		}},
		{"Reset", []Item{
			run("atmos.reset", "Undo all changes", "Does everything in this list. Your files are copied first.", "Undo all").confirm("Every setting goes back to what it was before Atmos changed it, and saved profiles are removed. History stays."),
			list(resetPlan, "Nothing to undo", "atmos.reset_plan").find("what is undone").holds("changes"),
		}},
	},
}
