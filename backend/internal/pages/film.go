package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var filmPage = Page{
	Slug: "film", Group: Devices, Label: "Film",
	About: "HDR, color, and smooth motion, and how videos are played.",
	Sections: []Section{
		{"Color and motion", []Item{
			note("A new color, depth, refresh rate, or profile is undone by itself unless you keep it, in case the screen goes dark."),
			list(rows.FilmDisplays, "No display was found", "film.displays"),
		}},
		{"Full-screen videos and games", []Item{
			set("film.auto_hdr", "Automatic HDR", "Switches the display to HDR while something in HDR fills the screen."),
			set("film.direct_scanout", "Direct scanout", "Less delay in full screen. Asks you to confirm."),
		}},
		{"Video player", []Item{
			set("film.decoding", "Decode videos with", "For mpv. The graphics card uses less power."),
			set("film.audio_languages", "Audio languages", "For mpv. Language codes, such as en, da. Leave this empty for automatic."),
			set("film.subtitle_languages", "Subtitle languages", "For mpv. Language codes, such as en, da. Leave this empty for automatic."),
		}},
		{"Related", []Item{
			link("displays"),
			link("graphics"),
		}},
	},
}
