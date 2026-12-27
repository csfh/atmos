package metrics

import (
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"slices"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// carried is what a profile and an Omafile hold: how the desktop looks and behaves. Left out is
// what belongs to one machine or needs a password, and whether the microphone is recorded, which a file
// from somebody else shouldn't turn on. The theme goes first, as it brings its own
// wallpaper and corners.
var carried = []string{
	"appearance.theme", "appearance.dark", "appearance.accent", "appearance.font", "appearance.icons", "appearance.text_size",
	"appearance.wallpaper_intros",
	"windows.no_gaps", "windows.gaps_in", "windows.gaps_out", "windows.border", "windows.corners", "windows.transparency", "windows.blur", "windows.blur_size", "windows.shadow",
	"windows.dim_inactive", "windows.inactive_opacity", "windows.animations", "windows.layout", "windows.single_square",
	"windows.resize_on_border", "windows.snap", "windows.blur_style", "windows.wobble", "windows.motion_blur", "windows.tearing",
	"bar.position", "bar.background", "bar.visible", "bar.height", "bar.width", "bar.clock", "bar.clock_side",
	"dock.visibility", "dock.position", "dock.background", "dock.apps",
	"notifications.do_not_disturb",
	"idle.dim", "idle.screensaver", "idle.lock", "idle.suspend", "idle.screensaver_enabled", "idle.stay_awake",
	"displays.night_light",
	"input.sensitivity", "input.acceleration", "input.natural_scroll", "input.scroll_factor", "input.left_handed",
	"input.touchpad_natural_scroll", "input.tap_to_click", "input.touchpad_scroll_factor", "input.disable_while_typing",
	"input.repeat_rate", "input.repeat_delay", "input.numlock", "input.caps_lock",
	"input.focus", "input.hide_pointer", "input.middle_click_paste", "input.scroll_method", "input.scroll_button",
	"accessibility.reduce_motion", "accessibility.high_contrast", "accessibility.cursor_size",
	"workspaces.swipe", "workspaces.back_and_forth", "workspaces.move_pointer",
	"capture.screenshot_format", "capture.recording_format",
	"defaults.browser", "defaults.terminal", "defaults.editor",
}

func settingsNow(h *Host) map[string]any {
	now := map[string]any{}
	for _, name := range carried {
		// What was set elsewhere to a value of its own can't be set again.
		if v, err := h.Value(name); err == nil && h.Takes(name, v) {
			now[name] = v
		}
	}
	return now
}

func readSettings(text string) (map[string]any, error) {
	var wanted map[string]any
	if err := json.Unmarshal([]byte(text), &wanted); err != nil {
		return nil, fmt.Errorf("the settings can't be read: %w", err)
	}
	return wanted, nil
}

// differing is which of these settings are another way now, in the order in which they are changed. What was
// read for it is kept in now.
func differing(h *Host, wanted, now map[string]any) []string {
	differs := []string{}
	for _, key := range carried {
		want, has := wanted[key]
		if !has {
			continue
		}
		if _, known := now[key]; !known {
			now[key], _ = h.Value(key)
		}
		if now[key] != want {
			differs = append(differs, key)
		}
	}
	return differs
}

// gather is how the settings are now, as JSON. What can't be read isn't in it.
func gather(h *Host) (string, error) {
	text, err := json.MarshalIndent(settingsNow(h), "", "  ")
	return string(text), err
}

// put changes what differs, and tells what it couldn't change.
func put(h *Host, text string) (string, error) {
	wanted, err := readSettings(text)
	if err != nil {
		return "", err
	}
	changed := 0
	for _, name := range carried {
		want, ok := wanted[name]
		if !ok {
			continue
		}
		if now, err := h.Fresh().Value(name); err == nil && now == want {
			continue
		}
		if err := h.Change(name, want); err != nil {
			h.Miss(name, err)
			continue
		}
		changed++
	}
	for _, name := range slices.Sorted(maps.Keys(wanted)) {
		if slices.Contains(carried, name) {
			continue
		}
		h.Miss(name, errors.New("not allowed in settings files and profiles"))
	}
	switch changed {
	case 0:
		return "No settings changed.", nil
	case 1:
		return "1 setting changed.", nil
	}
	return fmt.Sprintf("%d settings changed.", changed), nil
}
