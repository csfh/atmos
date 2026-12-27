package metrics

import (
	"maps"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(hyprLevel("input.repeat_rate", "input.repeat_rate", PerSecond, 10, 100, 1))
	Register(hyprLevel("input.repeat_delay", "input.repeat_delay", Milliseconds, 150, 1000, 10))
	Register(hyprToggle("input.numlock", "input.numlock_by_default"))
	Register(Choice{
		// With a layout that somebody can't type with they couldn't undo it either, so it goes back by itself.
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
