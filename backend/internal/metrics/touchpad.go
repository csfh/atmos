package metrics

import (
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(hyprToggle("input.touchpad_natural_scroll", "input.touchpad.natural_scroll"))
	Register(hyprToggle("input.tap_to_click", "input.touchpad.tap_to_click"))
	Register(hyprLevel("input.touchpad_scroll_factor", "input.touchpad.scroll_factor", Factor, 0.1, 3, 0.1))
	Register(hyprToggle("input.disable_while_typing", "input.touchpad.disable_while_typing"))
}

// touchpads finds them among what the kernel knows, by the rule of udev and so of libinput: they
// feel fingers but no pen, and aren't on a screen. Not all have it in their name. They are called
// as Hyprland calls them.
func touchpads(known string) []string {
	const finger, pen, direct = 0x145, 0x140, 1
	has := func(bits []string, bit int) bool {
		// Words of 64 bits, the highest first.
		i := len(bits) - 1 - bit/64
		if i < 0 {
			return false
		}
		word, err := strconv.ParseUint(bits[i], 16, 64)
		return err == nil && word>>(bit%64)&1 == 1
	}
	var names []string
	for device := range strings.SplitSeq(known, "\n\n") {
		name := ""
		var keys, properties []string
		for l := range strings.SplitSeq(device, "\n") {
			if v, ok := strings.CutPrefix(l, "N: Name="); ok {
				name = strings.ReplaceAll(strings.ToLower(strings.Trim(v, `"`)), " ", "-")
			} else if v, ok := strings.CutPrefix(l, "B: KEY="); ok {
				keys = strings.Fields(v)
			} else if v, ok := strings.CutPrefix(l, "B: PROP="); ok {
				properties = strings.Fields(v)
			}
		}
		if name != "" && has(keys, finger) && !has(keys, pen) && !has(properties, direct) {
			names = append(names, name)
		}
	}
	return names
}
