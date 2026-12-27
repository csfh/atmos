package pages

var appearancePage = Page{
	Slug: "appearance", Group: Desktop, Label: "Appearance",
	About: "Theme, wallpaper, colors, app icons, and text.",
	Sections: []Section{
		{"Theme", []Item{
			draw(themes, "appearance.theme", "appearance.themes"),
		}},
		{"More themes", []Item{
			run("appearance.browse_themes", "Browse themes", "Opens omarchy.org/themes in your browser.", "Open"),
			run("appearance.add_theme", "Add a theme", "Downloads a theme from its Git address, and applies it. Opens in a terminal window.", "Add").fields(field("address", "Git address").long().example("github.com/name/theme")),
			run("appearance.update_themes", "Update added themes", "Gets their latest versions in a terminal window.", "Update"),
		}},
		{"Wallpaper", []Item{
			run("appearance.add_wallpaper", "Add a wallpaper", "Adds a picture or video to the current theme.", "Choose").opens("png", "jpg", "jpeg", "webp", "gif", "mp4", "webm"),
			set("appearance.wallpaper_intros", "Play intro videos", "Some wallpapers have one. It plays when you log in or choose the wallpaper or its theme."),
			draw(wallpapers, "appearance.wallpaper", "appearance.wallpapers"),
		}},
		{"Colors", []Item{
			set("appearance.dark", "Dark mode", "Asks apps to use their dark appearance. Changing the theme also sets this."),
			draw(accents, "appearance.accent"),
		}},
		{"App icons", []Item{
			draw(iconSets, "appearance.icons", "appearance.icon_sets"),
		}},
		{"More icon sets", []Item{
			run("appearance.add_icon_set", "Add an icon set", "Downloads an icon set from its Git address, and applies it. Opens in a terminal window.", "Add").fields(field("address", "Git address").long().example("github.com/name/icons")),
			run("appearance.update_icon_sets", "Update added icon sets", "Gets their latest versions in a terminal window.", "Update"),
		}},
		{"Fonts and text", []Item{
			set("appearance.font", "Font", "Used in terminals, the bar, and menus."),
			set("appearance.text_size", "Text size", "Used in the bar, menus, terminals, and many apps."),
		}},
		{"Boot and login", []Item{
			run("system.boot_colors", "Boot and login screens", "Applies the theme's colors to them. Asks for your password.", "Apply colors"),
		}},
		{"Related", []Item{
			link("accessibility"),
		}},
	},
}
