package metrics

import (
	"fmt"
	"maps"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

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
	Register(hyprToggle("input.touchpad_natural_scroll", "input.touchpad.natural_scroll"))
	Register(hyprToggle("input.tap_to_click", "input.touchpad.tap_to_click"))
	Register(hyprLevel("input.touchpad_scroll_factor", "input.touchpad.scroll_factor", Factor, 0.1, 3, 0.1))
	Register(hyprToggle("input.disable_while_typing", "input.touchpad.disable_while_typing"))
	Register(hyprLevel("input.repeat_rate", "input.repeat_rate", PerSecond, 10, 100, 1))
	Register(hyprLevel("input.repeat_delay", "input.repeat_delay", Milliseconds, 150, 1000, 10))
	Register(hyprToggle("input.numlock", "input.numlock_by_default"))
	Register(Choice{
		// Typing "keep" is not possible with a layout nobody can use, so it goes back by itself.
		Name: "input.layout", On: Every(polled), Keep: NoHistory, Trial: true,
		Find:  keyboardLayouts,
		Read:  func(h *Host) (string, error) { a, err := hyprOption(h, "input.kb_layout"); return a.text(), err },
		Write: func(h *Host, layout string) error { return setHyprOption(h, "input.kb_layout", layout) },
	})
	Register(Choice{
		Name: "input.caps_lock", On: Every(polled), Keep: NoHistory,
		Options: []string{"omarchy", "caps", "escape", "ctrl"},
		Read: func(h *Host) (string, error) {
			a, err := hyprOption(h, "input.kb_options")
			for name, option := range capsLock {
				if option != "" && strings.Contains(a.text(), option) {
					return name, err
				}
			}
			return "caps", err
		},
		Write: func(h *Host, does string) error {
			a, err := hyprOption(h, "input.kb_options")
			if err != nil {
				return err
			}
			// The other options, such as a key that switches layouts, stay.
			var options []string
			for option := range strings.SplitSeq(a.text(), ",") {
				if option != "" && !isCapsLock(option) {
					options = append(options, option)
				}
			}
			if option := capsLock[does]; option != "" {
				options = append(options, option)
			}
			return setHyprOption(h, "input.kb_options", strings.Join(options, ","))
		},
	})
	Register(Table{
		Name: "input.devices", On: Every(5 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("name"), TextColumn("kind")},
		Read:    inputDevices,
	})
}

func init() {
	Register(Toggle{
		Name: "accessibility.reduce_motion", On: settingsFile, Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			v, err := setting(h, desktop, "enable-animations")
			return v == "false", err
		},
		Write: func(h *Host, on bool) error {
			return h.Run("gsettings", "set", desktop, "enable-animations", fmt.Sprint(!on))
		},
	})
	Register(Toggle{
		Name: "accessibility.high_contrast", On: settingsFile, Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			v, err := setting(h, "org.gnome.desktop.a11y.interface", "high-contrast")
			return v == "true", err
		},
		Write: func(h *Host, on bool) error {
			return h.Run("gsettings", "set", "org.gnome.desktop.a11y.interface", "high-contrast", fmt.Sprint(on))
		},
	})
	Register(Level{
		Name: "accessibility.cursor_size", Unit: Pixels, Min: 16, Max: 96, Step: 8, On: settingsFile, Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			v, err := setting(h, desktop, "cursor-size")
			if err != nil {
				return 0, err
			}
			var size float64
			_, err = fmt.Sscan(v, &size)
			return size, err
		},
		Write: func(h *Host, size float64) error {
			theme, err := setting(h, desktop, "cursor-theme")
			if err != nil {
				return err
			}
			// Three places: GTK apps, what starts from now on, and the pointer on screen.
			if err := h.Run("gsettings", "set", desktop, "cursor-size", decimal(size)); err != nil {
				return err
			}
			code := fmt.Sprintf(`hl.env("XCURSOR_SIZE", %q) hl.env("HYPRCURSOR_SIZE", %q)`, decimal(size), decimal(size))
			if err := configure(h, "cursor.size", code, nil); err != nil {
				return err
			}
			return h.Run("hyprctl", "setcursor", theme, decimal(size))
		},
	})
	Register(hyprLevel("accessibility.zoom", "cursor.zoom_factor", Factor, 1, 5, 0.25))
	Register(hyprChoice("input.focus", "input.follow_mouse",
		"1", "Follows the pointer", "2", "On a click, scrolling follows the pointer", "3", "On a click, but not on the desktop", "0", "On a click"))
	Register(hyprLevel("input.hide_pointer", "cursor.inactive_timeout", Seconds, 0, 60, 1))
	Register(hyprToggle("input.middle_click_paste", "misc.middle_click_paste"))
	Register(hyprChoice("input.scroll_method", "input.scroll_method",
		byDefault, "Automatic", "2fg", "Two fingers", "edge", "Along the edge", "on_button_down", "While a button is held", "no_scroll", "Off"))
	Register(hyprChoice("input.scroll_button", "input.scroll_button",
		"0", "Automatic", "274", "Middle", "275", "Back", "276", "Forward"))
}

var capsLock = map[string]string{
	"omarchy": "omarchy:shift_caps_compose", "caps": "", "escape": "caps:escape", "ctrl": "ctrl:nocaps",
}

// isCapsLock is whether an option says what that key does, also one that Atmos doesn't offer.
func isCapsLock(option string) bool {
	return strings.HasPrefix(option, "caps:") || option == "compose:caps" || slices.Contains(slices.Collect(maps.Values(capsLock)), option)
}

// keyboardLayouts lists the ones X11 knows, and what is set now when that is a combination.
func keyboardLayouts(h *Host) ([]Option, error) {
	text, err := h.File("/usr/share/X11/xkb/rules/evdev.lst")
	if err != nil {
		return nil, err
	}
	var options []Option
	inside := false
	places, own := countries(h), ownNames(h)
	for l := range strings.Lines(string(text)) {
		if strings.HasPrefix(l, "!") {
			inside = strings.TrimSpace(l) == "! layout"
			continue
		}
		if code, name, ok := strings.Cut(strings.TrimSpace(l), " "); inside && ok {
			name = strings.TrimSpace(name)
			// A layout has the code of its country, if it is for one.
			country := strings.ToUpper(code)
			options = append(options, Option{Value: code, Label: name,
				Also: foundBy(code, own[withoutAside(name)], places[country], countryAlso[country], layoutAlso[code])})
		}
	}
	if now, err := hyprOption(h, "input.kb_layout"); err == nil && strings.Contains(now.text(), ",") {
		var names []string
		for code := range strings.SplitSeq(now.text(), ",") {
			code = strings.TrimSpace(code)
			if i := slices.IndexFunc(options, func(o Option) bool { return o.Value == code }); i >= 0 {
				code = options[i].Label
			}
			names = append(names, code)
		}
		options = append(options, Option{Value: now.text(), Label: strings.Join(names, ", ")})
	}
	return options, nil
}

func inputDevices(h *Host) ([]Row, error) {
	type device struct{ Address, Name string }
	var all struct{ Mice, Keyboards, Touch, Tablets []device }
	if err := h.Hyprland("devices", &all); err != nil {
		return nil, err
	}
	parts := map[string][]string{}
	for kind, devices := range map[string][]device{"Mouse": all.Mice, "Keyboard": all.Keyboards, "Touchscreen": all.Touch, "Tablet": all.Tablets} {
		for _, d := range devices {
			parts[kind] = append(parts[kind], d.Name)
		}
	}
	// The settings for touchpads are left out where there is none, so better no list than a wrong one.
	known, err := h.File("/proc/bus/input/devices")
	if err != nil {
		return nil, err
	}
	return wholeDevices(parts, touchpads(string(known))), nil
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

// noDevice is in the names of what types without being a keyboard or mouse that somebody has.
var noDevice = []string{"power-button", "sleep-button", "video-bus", "lid-switch", "virtual", "wmi-hotkeys", "hid-events"}

var numbered = regexp.MustCompile(`-\d+$`)

// wholeDevices puts together what Hyprland has as several, by kind: a mouse with side buttons is
// also a keyboard to it, and its media keys are one more. `x`, `x-1` and `x-keyboard` are all x.
func wholeDevices(parts map[string][]string, touchpads []string) []Row {
	there := map[string]bool{}
	for _, names := range parts {
		for _, name := range names {
			there[name] = true
		}
	}
	kinds := map[string]string{}
	for _, kind := range []string{"Keyboard", "Mouse", "Tablet", "Touchscreen"} {
		for _, part := range parts[kind] {
			name, itself := wholeDevice(part, there)
			// What has the plain name says best what it is. A mouse does so after its keys.
			if name != "" && (itself || kinds[name] == "") {
				kinds[name] = kind
			}
		}
	}
	for _, name := range touchpads {
		kinds[name] = "Touchpad"
	}
	var rows []Row
	for name, kind := range kinds {
		if kind == "Mouse" && strings.Contains(name, "touchpad") {
			kind = "Touchpad"
		}
		rows = append(rows, Row{"id": name, "name": deviceName(name), "kind": kind})
	}
	sortRows(rows, "kind", "name", "id")
	return rows
}

// wholeDevice is what something is a part of, and whether that is what it is itself. There is none for what nobody
// would call a device.
func wholeDevice(name string, there map[string]bool) (whole string, itself bool) {
	// `mx-master-3` has a number of its own.
	if rest := numbered.ReplaceAllString(name, ""); there[rest] {
		name = rest
	}
	itself = true
	for _, part := range []string{"-keyboard", "-mouse"} {
		if rest, ok := strings.CutSuffix(name, part); ok && there[rest] {
			name, itself = rest, false
		}
	}
	// Webcams and microphones have media keys, too.
	media := strings.HasSuffix(name, "-consumer-control") || strings.HasSuffix(name, "-system-control")
	if media || slices.ContainsFunc(noDevice, func(no string) bool { return strings.Contains(name, no) }) {
		return "", false
	}
	return name, itself
}

// deviceName writes `razer-razer-basilisk` and `drop-inc.-ctrl` as people do.
func deviceName(name string) string {
	var words []string
	for word := range strings.SplitSeq(name, "-") {
		plain := strings.Trim(word, ".,")
		again := len(words) > 0 && words[len(words)-1] == word
		if plain == "" || again || len(words) > 0 && slices.Contains([]string{"inc", "corp", "co", "ltd", "llc", "gmbh"}, plain) {
			continue
		}
		words = append(words, word)
	}
	return titled(strings.Join(words, " "))
}
