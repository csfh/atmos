package pages

var accessibilityPage = Page{
	Slug: "accessibility", Group: Input, Label: "Accessibility",
	About: "Motion, contrast, cursor size, and zoom.",
	Sections: []Section{
		{"Vision and motion", []Item{
			set("accessibility.reduce_motion", "Reduce motion", "Turns off animations in apps that offer it. For the desktop, use Animations on the Windows page."),
			set("accessibility.high_contrast", "High contrast", "Stronger text, borders, and outlines in apps that offer it."),
			set("accessibility.cursor_size", "Cursor size", ""),
			set("accessibility.zoom", "Zoom", "Enlarges the screen around the pointer."),
		}},
		{"Related", []Item{
			link("appearance"),
			link("windows"),
			link("input"),
		}},
	},
}
