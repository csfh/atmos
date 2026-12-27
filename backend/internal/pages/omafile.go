package pages

var omafilePage = Page{
	Slug: "omafile", Group: Admin, Label: "Omafile",
	About: "Save your settings to a file, or load them from one.",
	Sections: []Section{
		{"Settings file", []Item{
			run("omafile.save", "Save settings to a file", "Writes your settings as Markdown, which you can read, keep, and share.", "Save as").saves("omafile.md"),
			run("omafile.use", "Load settings from a file", "Shows what would change before replacing your settings.", "Choose").opens("md").first("check", true),
			note("The file contains no passwords, and can't change settings that need one."),
		}},
		{"Related", []Item{
			link("profiles"),
			link("changes"),
		}},
	},
}
