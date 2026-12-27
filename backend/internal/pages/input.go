package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var inputPage = Page{
	Slug: "input", Group: Input, Label: "Input",
	About: "Mouse, touchpad, and keyboard.",
	Sections: []Section{
		{"Pointer", []Item{
			set("input.sensitivity", "Pointer speed", "0 is the default speed."),
			set("input.acceleration", "Pointer acceleration", "Flat ignores how fast you move the mouse."),
			set("input.natural_scroll", "Natural scrolling", "Content moves in the same direction as your fingers, like on a phone."),
			set("input.scroll_factor", "Scroll distance", ""),
			set("input.left_handed", "Left-handed mouse", "Swaps the left and right mouse buttons. Asks you to confirm."),
			set("input.scroll_method", "Scroll with", "Automatic is the wheel of a mouse, and two fingers on a touchpad."),
			set("input.scroll_button", "Button to scroll with", "Hold it and move the pointer."),
			set("input.middle_click_paste", "Paste with the middle button", "Pastes the text that you selected last."),
			set("input.focus", "Active window", "Which window you type in."),
			set("input.hide_pointer", "Hide the pointer after", "When it hasn't moved for this long."),
		}},
		{"Touchpad", []Item{
			set("input.touchpad_natural_scroll", "Natural scrolling on the touchpad", ""),
			set("input.tap_to_click", "Tap to click", "A light tap counts as a click."),
			set("input.disable_while_typing", "Disable touchpad while typing", ""),
			set("input.touchpad_scroll_factor", "Scroll distance on the touchpad", ""),
		}},
		{"Keyboard", []Item{
			set("input.layout", "Keyboard layout", "Asks you to confirm a new layout."),
			set("input.caps_lock", "Caps Lock key", "Compose turns the next keys you press into an accent or a symbol."),
			set("input.repeat_delay", "Repeat delay", "How long to hold a key before it repeats."),
			set("input.repeat_rate", "Repeat rate", "How often a held key repeats."),
			set("input.numlock", "Turn on Num Lock at startup", ""),
		}},
		{"Connected devices", []Item{
			list(rows.Devices, "No devices", "input.devices"),
		}},
		{"Compose sequences", []Item{
			run("input.add_compose", "Add a sequence", "Types a symbol or a line of text. Sequences you add are listed first.", "Add").fields(field("keys", "Keys").example("Space n"), field("text", "Text").example("name@example.com")),
			note(composeFirst),
			note(noCompose),
			list(rows.Sequences, "No sequences", "input.compose").find("sequences"),
		}},
		{"Related", []Item{
			link("accessibility"),
		}},
	},
}
