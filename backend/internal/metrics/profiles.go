package metrics

import (
	"encoding/json"
	"errors"
	"fmt"
	"maps"
	"os"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"sync"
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
		Columns: []Column{TextColumn("name"), NumberColumn("settings", Count), FlagColumn("active"), TextColumn("differs")},
		Read:    profiles,
	})
	Offer(Action{Name: "profiles.save", Takes: []Column{TextColumn("name")}, Logs: func(_ *Host, a Args) string { return a.Text("name") }, Run: func(h *Host, a Args) (string, error) {
		file, err := profileFile(h, a.Text("name"))
		if err != nil {
			return "", err
		}
		return "", h.Edit(file, func(had string) (string, error) {
			if had != "" {
				return "", fmt.Errorf("a profile called %s already exists", a.Text("name"))
			}
			return gather(h)
		})
	}})
	Offer(Action{Name: "profiles.update", Takes: []Column{TextColumn("name")}, Logs: func(_ *Host, a Args) string { return a.Text("name") }, Run: func(h *Host, a Args) (string, error) {
		file, err := profileFile(h, a.Text("name"))
		if err != nil {
			return "", err
		}
		return "", h.Edit(file, func(had string) (string, error) {
			if had == "" {
				return "", fmt.Errorf("there is no profile called %s", a.Text("name"))
			}
			return gather(h)
		})
	}})
	Offer(Action{Name: "profiles.use", Takes: []Column{TextColumn("name"), TextColumn("as").Optional()}, Logs: func(_ *Host, a Args) string { return a.Text("name") }, Run: func(h *Host, a Args) (string, error) {
		file, err := profileFile(h, a.Text("name"))
		if err != nil {
			return "", err
		}
		text, err := h.File(file)
		if err != nil {
			return "", fmt.Errorf("there is no profile called %s", a.Text("name"))
		}
		return earlier.keep(h, a.Text("as"), func() (string, error) { return put(h, string(text)) })
	}})
	// It puts back what was there before a profile or an Omafile was used as this.
	Offer(Action{Name: "profiles.restore", Takes: []Column{TextColumn("as")}, Run: func(h *Host, a Args) (string, error) {
		settings, ok := earlier.of(a.Text("as"))
		if !ok {
			return "", errors.New("the settings from before are no longer known. The Changes page can undo them one by one")
		}
		return put(h, settings)
	}})
	Offer(Action{Name: "profiles.remove", Takes: []Column{TextColumn("name")}, Logs: func(_ *Host, a Args) string { return a.Text("name") }, Run: func(h *Host, a Args) (string, error) {
		file, err := profileFile(h, a.Text("name"))
		if err != nil {
			return "", err
		}
		return "", h.Edit(file, func(string) (string, error) { return "", nil })
	}})
	Offer(Action{Name: "omafile.save", Takes: []Column{TextColumn("file")}, Run: func(h *Host, a Args) (string, error) {
		file, err := chosen(h, a.Text("file"))
		if err != nil {
			return "", err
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
		return "Saved to " + file, err
	}})
	Offer(Action{Name: "omafile.use", Takes: []Column{TextColumn("file"), FlagColumn("check"), TextColumn("as").Optional()}, Run: func(h *Host, a Args) (string, error) {
		file, err := chosen(h, a.Text("file"))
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
		if a.Flag("check") { // only says what it would change
			wanted, err := readSettings(settings)
			return strings.Join(differing(h, wanted, map[string]any{}), " "), err
		}
		return earlier.keep(h, a.Text("as"), func() (string, error) { return put(h, settings) })
	}})
}

// earlier is how the settings were before profiles and Omafiles were used, by what whoever asked called that.
var earlier before

type before struct {
	mu       sync.Mutex
	names    []string // the latest last
	settings map[string]string
}

// keep notes all that is another way after use, which may be more than it says itself: a theme brings its
// own wallpaper and corners.
func (b *before) keep(h *Host, name string, use func() (string, error)) (string, error) {
	// More than the window goes back.
	const most = 64
	if name == "" {
		return use()
	}
	was := settingsNow(h.Fresh())
	said, err := use()
	now := settingsNow(h.Fresh())
	maps.DeleteFunc(was, func(name string, v any) bool { return now[name] == v })
	text, _ := json.Marshal(was)
	b.mu.Lock()
	defer b.mu.Unlock()
	if b.settings == nil {
		b.settings = map[string]string{}
	}
	b.names = append(slices.DeleteFunc(b.names, func(had string) bool { return had == name }), name)
	b.settings[name] = string(text)
	if len(b.names) > most {
		delete(b.settings, b.names[0])
		b.names = b.names[1:]
	}
	return said, err
}

func (b *before) of(name string) (string, bool) {
	b.mu.Lock()
	defer b.mu.Unlock()
	settings, ok := b.settings[name]
	return settings, ok
}

func profileFile(h *Host, name string) (string, error) {
	if !profileName.MatchString(name) {
		return "", errors.New("a name can have up to 40 letters, digits, spaces, and dashes")
	}
	return h.Home(profileFolder + "/" + name + ".json"), nil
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
	var differs []string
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

// put changes what differs and says what it could not change, by the reason. The window looks for "Couldn't
// change" and puts the names of the settings on its pages in place of these.
func put(h *Host, text string) (string, error) {
	wanted, err := readSettings(text)
	if err != nil {
		return "", err
	}
	changed := 0
	var reasons []string
	missed := map[string][]string{}
	miss := func(name, reason string) {
		if _, had := missed[reason]; !had {
			reasons = append(reasons, reason)
		}
		missed[reason] = append(missed[reason], name)
	}
	for _, name := range carried {
		want, ok := wanted[name]
		if !ok {
			continue
		}
		if now, err := h.Fresh().Value(name); err == nil && now == want {
			continue
		}
		if err := h.Change(name, want); err != nil {
			miss(name, strings.TrimRight(Why(err), "."))
			continue
		}
		changed++
	}
	for _, name := range slices.Sorted(maps.Keys(wanted)) {
		if slices.Contains(carried, name) {
			continue
		}
		// It may be anything that somebody has written.
		if strings.Trim(name, "abcdefghijklmnopqrstuvwxyz._") != "" {
			name = strconv.Quote(name)
		}
		miss(name, "not allowed in settings files and profiles")
	}
	said := fmt.Sprintf("%d settings changed.", changed)
	switch changed {
	case 0:
		said = "No settings changed."
	case 1:
		said = "1 setting changed."
	}
	for _, reason := range reasons {
		said += fmt.Sprintf(" Couldn't change %s: %s.", strings.Join(missed[reason], ", "), reason)
	}
	return said, nil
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
		rows = append(rows, Row{"name": name, "settings": float64(len(settings)), "active": active, "differs": strings.Join(differs, " ")})
	}
	sortRows(rows, "name")
	return rows, nil
}
