package pages

var defaultsPage = Page{
	Slug: "defaults", Group: Apps, Label: "Defaults",
	About: "Your default browser, terminal, editor, and coding agent.",
	Sections: []Section{
		{"Default apps", []Item{
			set("defaults.browser", "Browser", ""),
			set("defaults.terminal", "Terminal", ""),
			set("defaults.editor", "Editor", ""),
			set("defaults.agent", "Coding agent", ""),
			note("Only installed apps are listed."),
		}},
		{"Related", []Item{
			link("agentic"),
			link("applications"),
		}},
	},
}
