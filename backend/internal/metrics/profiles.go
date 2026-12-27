package metrics

import (
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"os"
	"path"
	"regexp"
	"slices"
	"strings"
	"time"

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

const profileFolder = ".config/atmos/profiles"

// An Omafile is Markdown with the settings in a block, so it can be read and explained too.
const omafileStart, omafileEnd = "```json omafile\n", "\n```"

var profileName = regexp.MustCompile(`^[\p{L}\p{N}][\p{L}\p{N} _-]{0,39}$`)

func init() {
	Register(Table{
		Name: "profiles.saved", On: Every(5 * time.Second), Key: "name",
		Columns: []Column{TextColumn("name"), NumberColumn("settings", Count), FlagColumn("active"), ListColumn("differs")},
		Read:    profiles,
	})
	// Both save the settings as they are, unless others are given, as JSON.
	takes := []Column{TextColumn("name"), TextColumn("settings").Optional()}
	Offer(Action{
		Name: "profiles.save", Takes: takes,
		Changes: func(_ *Host, a Args) (Effect, error) {
			return Effect{Of: a.Text("name"), Undo: Back("profiles.remove", Args{"name": a.Text("name")})}, nil
		},
		Run: func(h *Host, a Args) (string, error) { return "", saveProfile(h, a, true) },
	})
	Offer(Action{
		Name: "profiles.update", Takes: takes, Changes: profileBack("profiles.update"),
		Run: func(h *Host, a Args) (string, error) { return "", saveProfile(h, a, false) },
	})
	Offer(Action{
		Name: "profiles.use", Takes: []Column{TextColumn("name")},
		Changes: func(_ *Host, a Args) (Effect, error) {
			return Effect{Of: a.Text("name"), Settings: carried}, nil
		},
		Run: func(h *Host, a Args) (string, error) {
			text, err := profile(h, a.Text("name"))
			if err != nil {
				return "", err
			}
			return put(h, text)
		},
	})
	Offer(Action{
		Name: "profiles.remove", Takes: []Column{TextColumn("name")}, Changes: profileBack("profiles.save"),
		Run: func(h *Host, a Args) (string, error) {
			file, err := profileFile(h, a.Text("name"))
			if err != nil {
				return "", err
			}
			return "", h.Edit(file, func(string) (string, error) { return "", nil })
		},
	})
}

func init() {
	Offer(Action{Name: "omafile.save", Takes: []Column{TextColumn("file")}, Run: func(h *Host, a Args) (string, error) {
		file, err := chosen(h, a.Text("file"))
		if err != nil {
			return "", About("file", err)
		}
		settings, err := gather(h)
		if err != nil {
			return "", err
		}
		err = h.Edit(file, func(had string) (string, error) {
			if had != "" && !strings.Contains(had, omafileStart) {
				return "", errors.New("a file with that name already exists")
			}
			if before, rest, ok := strings.Cut(had, omafileStart); ok { // what was written around it stays
				_, after, _ := strings.Cut(rest, omafileEnd)
				return before + omafileStart + settings + omafileEnd + after, nil
			}
			return "# My Omarchy\n\nOpen this file on the Omafile page of Atmos to use these settings.\n\n" + omafileStart + settings + omafileEnd + "\n", nil
		})
		return "Saved to " + file, About("file", err)
	}})
	Offer(Action{
		Name: "omafile.use", Takes: []Column{TextColumn("file"), FlagColumn("check")},
		Changes: func(_ *Host, a Args) (Effect, error) {
			if a.Flag("check") { // it only says what it would change
				return Effect{}, nil
			}
			return Effect{Of: path.Base(a.Text("file")), Settings: carried}, nil
		},
		Run: func(h *Host, a Args) (string, error) {
			settings, err := omafile(h, a.Text("file"))
			if err != nil {
				return "", About("file", err)
			}
			if a.Flag("check") {
				wanted, err := readSettings(settings)
				if err != nil {
					return "", err
				}
				differs := differing(h, wanted, map[string]any{})
				if len(differs) == 0 {
					return "Nothing in this file would change your settings.", nil
				}
				h.WouldChange(differs)
				return "", nil
			}
			return put(h, settings)
		},
	})
}

// omafile are the settings in one, as JSON.
func omafile(h *Host, typed string) (string, error) {
	file, err := chosen(h, typed)
	if err != nil {
		return "", err
	}
	if info, err := os.Stat(h.Path(file)); err != nil || !info.Mode().IsRegular() || info.Size() > 1<<20 {
		return "", fmt.Errorf("there is no Omafile at %s", file)
	}
	text, err := h.File(file)
	if err != nil {
		return "", err
	}
	_, settings, ok := strings.Cut(string(text), omafileStart)
	if !ok {
		return "", fmt.Errorf("%s is not an Omafile", file)
	}
	settings, _, _ = strings.Cut(settings, omafileEnd)
	return settings, nil
}

func profileFile(h *Host, name string) (string, error) {
	if !profileName.MatchString(name) {
		return "", About("name", errors.New("a name can have up to 40 letters, digits, spaces, dashes, and underscores"))
	}
	return h.Home(profileFolder + "/" + name + ".json"), nil
}

// profile are the settings in one, as JSON.
func profile(h *Host, name string) (string, error) {
	file, err := profileFile(h, name)
	if err != nil {
		return "", err
	}
	text, err := h.File(file)
	if err != nil {
		return "", About("name", fmt.Errorf("there is no profile called %s", name))
	}
	return string(text), nil
}

// profileBack is what changes a profile whose settings this action brings back.
func profileBack(action string) func(*Host, Args) (Effect, error) {
	return func(h *Host, a Args) (Effect, error) {
		name := a.Text("name")
		settings, err := profile(h, name)
		return Effect{Of: name, Undo: Back(action, Args{"name": name, "settings": settings})}, err
	}
}

// saveProfile puts settings in a new profile, or in one that is there.
func saveProfile(h *Host, a Args, anew bool) error {
	name, settings := a.Text("name"), a.Text("settings")
	file, err := profileFile(h, name)
	if err != nil {
		return err
	}
	if settings != "" {
		if _, err := readSettings(settings); err != nil {
			return About("settings", err)
		}
	}
	return h.Edit(file, func(had string) (string, error) {
		switch {
		case anew && had != "":
			return "", About("name", fmt.Errorf("a profile called %s already exists", name))
		case !anew && had == "":
			return "", About("name", fmt.Errorf("there is no profile called %s", name))
		case settings != "":
			return settings, nil
		}
		return gather(h)
	})
}

// gather is how the settings are now, as JSON. What can't be read isn't in it.
func gather(h *Host) (string, error) {
	text, err := json.MarshalIndent(settingsNow(h), "", "  ")
	return string(text), err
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

// profiles lists them, with the settings that each would change, in the order in which it does.
func profiles(h *Host) ([]Row, error) {
	names, err := h.List(h.Home(profileFolder))
	if err != nil {
		return nil, err
	}
	var rows []Row
	now := map[string]any{}
	for _, file := range names {
		name, ok := strings.CutSuffix(file, ".json")
		if !ok || !profileName.MatchString(name) {
			continue
		}
		text, err := h.File(h.Home(profileFolder + "/" + file))
		if err != nil {
			return nil, err
		}
		var settings map[string]any
		if json.Unmarshal(text, &settings) != nil {
			continue
		}
		differs := differing(h, settings, now)
		active := len(settings) > 0 && len(differs) == 0
		for key := range settings {
			active = active && slices.Contains(carried, key)
		}
		rows = append(rows, Row{"name": name, "settings": float64(len(settings)), "active": active, "differs": differs})
	}
	sortRows(rows, "name")
	return rows, nil
}
