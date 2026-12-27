package metrics

import (
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	sensitivity := hyprLevel("input.sensitivity", "input.sensitivity", Factor, -1, 1, 0.05)
	sensitivity.Usual = new(0.0)
	Register(sensitivity)
	Register(Choice{
		Name: "input.acceleration", Options: []string{"default", "flat", "adaptive"}, On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			a, err := hyprOption(h, "input.accel_profile")
			switch v := a.text(); {
			case v == "" || err != nil:
				return "default", err
			case strings.HasPrefix(v, "custom"):
				return "default", Absent("a custom curve is set in ~/.config/hypr/input.lua")
			default:
				return v, nil
			}
		},
		Write: func(h *Host, v string) error {
			if v == "default" {
				v = ""
			}
			return setHyprOption(h, "input.accel_profile", v)
		},
	})
	Register(hyprToggle("input.natural_scroll", "input.natural_scroll"))
	Register(hyprLevel("input.scroll_factor", "input.scroll_factor", Factor, 0.1, 3, 0.1))
	// Whoever switched it on by accident can no longer click it off, so it goes back by itself.
	lefty := hyprToggle("input.left_handed", "input.left_handed")
	lefty.Trial = true
	Register(lefty)
}

func init() {
	Register(hyprChoice("input.focus", "input.follow_mouse",
		"1", "Follows the pointer", "2", "On a click, scrolling follows the pointer", "3", "On a click, but not on the desktop", "0", "On a click"))
	Register(hyprLevel("input.hide_pointer", "cursor.inactive_timeout", Seconds, 0, 60, 1))
	Register(hyprToggle("input.middle_click_paste", "misc.middle_click_paste"))
	Register(hyprChoice("input.scroll_method", "input.scroll_method",
		byDefault, "Automatic", "2fg", "Two fingers", "edge", "Along the edge", "on_button_down", "While a button is held", "no_scroll", "Off"))
	Register(hyprChoice("input.scroll_button", "input.scroll_button",
		"0", "Automatic", "274", "Middle", "275", "Back", "276", "Forward"))
}
