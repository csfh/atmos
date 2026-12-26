package metrics

import (
	"bytes"
	"errors"
	"io"
	"io/fs"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const (
	omarchyShare = "/usr/share/omarchy/"
	omarchyState = ".local/state/omarchy/"
	currentTheme = omarchyState + "current/theme/"
	desktop      = "org.gnome.desktop.interface"
)

// The files that say how the desktop looks. Whoever changes them, the window follows at once.
var (
	colorsFile   = Files(polled/4, currentTheme+"colors.toml")
	styleFiles   = Files(polled, shellStyle, currentTheme+"shell.toml")
	configFile   = Files(polled, shellConfig)
	switchFiles  = Files(polled, omarchyState+"toggles/", omarchyState+"indicators/")
	settingsFile = Files(polled, ".config/dconf/user")
	themeFiles   = Files(polled, omarchyState+"current/theme.name", ".config/omarchy/themes/")
	iconFiles    = Files(5*time.Second, omarchyState+"current/icons.name", ".config/omarchy/icons/")
	// drawnIcons is written once the icons of all apps are drawn, in the colors of another theme or by another set.
	drawnIcons = omarchyState + "current/icons.revision"
	fontFile   = Files(5*time.Second, ".config/fontconfig/fonts.conf")
)

func init() {
	Register(Choice{
		Name: "appearance.theme", On: themeFiles, Keep: NoHistory,
		Find:  themes,
		Read:  func(h *Host) (string, error) { return stateLine(h, "current/theme.name") },
		Write: func(h *Host, theme string) error { return slowly(h, "omarchy-theme-set", theme) },
	})
	// What the window paints itself with.
	Register(Table{
		Name: "appearance.colors", On: colorsFile, Key: "name",
		Columns: []Column{TextColumn("name"), TextColumn("value")},
		Read:    themeColors,
	})
	// Every installed theme with the colors that a preview of it needs.
	Register(Table{
		Name: "appearance.themes", On: EveryAnd(time.Minute, omarchyState+"current/theme.name", ownThemes), Key: "slug",
		Columns: []Column{
			TextColumn("slug"), TextColumn("name"), FlagColumn("dark"), FlagColumn("own"),
			TextColumn("background").Optional(), TextColumn("foreground").Optional(), TextColumn("accent").Optional(),
		},
		Read: themePalettes,
	})
	Register(Toggle{
		Name: "appearance.dark", On: settingsFile, Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			scheme, err := setting(h, desktop, "color-scheme")
			return scheme == "prefer-dark", err
		},
		Write: func(h *Host, dark bool) error {
			scheme, theme := "prefer-light", "Adwaita"
			if dark {
				scheme, theme = "prefer-dark", "Adwaita-dark"
			}
			if err := h.Run("gsettings", "set", desktop, "gtk-theme", theme); err != nil {
				return err
			}
			return h.Run("gsettings", "set", desktop, "color-scheme", scheme)
		},
	})
	Register(Choice{
		Name: "appearance.accent", On: settingsFile, Keep: NoHistory,
		Options: []string{"blue", "teal", "green", "yellow", "orange", "red", "pink", "purple", "slate"},
		Read:    func(h *Host) (string, error) { return setting(h, desktop, "accent-color") },
		Write:   func(h *Host, color string) error { return h.Run("gsettings", "set", desktop, "accent-color", color) },
	})
	Register(Choice{
		Name: "appearance.wallpaper", On: Every(polled), Keep: NoHistory,
		Find:  wallpapers,
		Read:  wallpaper,
		Write: func(h *Host, file string) error { return slowly(h, "omarchy-theme-bg-set", file) },
	})
	// Omarchy plays a video that a wallpaper has of its own, until it stops at the picture.
	Register(Toggle{
		Name: "appearance.wallpaper_intros", On: switchFiles, Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			if !h.Has(introSwitch) {
				return false, Absent("this version of Omarchy doesn't have this setting")
			}
			return !h.Exists(h.Home(omarchyState + "toggles/background-intros-off")), nil
		},
		Write: func(h *Host, on bool) error {
			return h.Run(introSwitch, map[bool]string{true: "enable", false: "disable"}[on])
		},
	})
	Offer(Action{
		Name: "appearance.add_wallpaper", Takes: []Column{TextColumn("file")},
		// Its file stays in the list, for whoever wants it again.
		Changes: func(_ *Host, a Args) (Effect, error) {
			return Effect{Of: pictureName(a.Text("file")), Settings: []string{"appearance.wallpaper"}}, nil
		},
		Run: func(h *Host, a Args) (string, error) { return "", addWallpaper(h, a.Text("file")) },
	})
	Offer(Action{
		Name: "appearance.remove_wallpaper", Takes: []Column{TextColumn("file")},
		Changes: named(pictureGiven),
		Run:     func(h *Host, a Args) (string, error) { return "", removeWallpaper(h, a.Text("file")) },
	})
	// The same ones to look at.
	Register(Table{
		Name: "appearance.wallpapers", On: Every(polled), Key: "file",
		Columns: []Column{TextColumn("file"), TextColumn("name"), TextColumn("preview"), FlagColumn("own")},
		Read:    wallpaperPreviews, Within: previewing + previewWithin,
	})
	Register(Choice{
		Name: "appearance.font", On: fontFile, Keep: NoHistory,
		Find:  func(h *Host) ([]Option, error) { return optionLines(h, "omarchy-font-list") },
		Read:  func(h *Host) (string, error) { return line(h, "omarchy-font-current") },
		Write: func(h *Host, font string) error { return slowly(h, "omarchy-font-set", font) },
	})
	Register(Choice{
		Name: "appearance.icons", On: iconFiles, Keep: NoHistory,
		Find:  func(h *Host) ([]Option, error) { return optionLines(h, "omarchy-icons-list") },
		Read:  func(h *Host) (string, error) { return line(h, "omarchy-icons-current") },
		Write: func(h *Host, icons string) error { return slowly(h, "omarchy-icons-set", icons) },
	})
	Register(Level{
		Name: "appearance.text_size", Unit: Pixels, Min: 9, Max: 20, On: styleFiles, Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			text, err := h.Text(h.Home(".config/omarchy/shell.toml"))
			if size, ok := tomlValue(text, "font", "base-size"); err == nil && ok {
				return strconv.ParseFloat(size, 64)
			}
			return 12, err // what Omarchy uses without the line
		},
		Write: func(h *Host, size float64) error { return slowly(h, "omarchy-display-text-size", luaValue(size)) },
	})

	Register(gapLevel("windows.gaps_in", gapOptions[0], 40))
	Register(gapLevel("windows.gaps_out", gapOptions[1], 60))
	Register(gapLevel("windows.border", gapOptions[2], 10))
	Register(Toggle{
		Name: "windows.no_gaps", On: Files(polled, omarchyState+"toggles/hypr/"), Keep: NoHistory,
		Read:  func(h *Host) (bool, error) { return h.Exists(h.Home(noGapsFile)), nil },
		Write: removeGaps,
	})
	Register(hyprToggle("windows.blur", "decoration.blur.enabled"))
	Register(hyprLevel("windows.blur_size", "decoration.blur.size", Pixels, 1, 20, 1))
	Register(hyprToggle("windows.shadow", "decoration.shadow.enabled"))
	Register(hyprToggle("windows.dim_inactive", "decoration.dim_inactive"))
	Register(hyprLevel("windows.inactive_opacity", "decoration.inactive_opacity", Factor, 0.5, 1, 0.05))
	Register(hyprToggle("windows.resize_on_border", "general.resize_on_border"))
	Register(hyprToggle("windows.snap", "general.snap.enabled"))
	Register(hyprChoice("windows.blur_style", "decoration.blur.variant",
		"0", "Plain", "1", "Frost", "8", "Acrylic", "10", "Haze", "6", "Prism", "4", "Water", "2", "Ripple", "3", "Drops", "5", "Fluid jar", "7", "Heat shimmer", "9", "Aurora"))
	Register(hyprToggle("windows.wobble", "decoration.wobble.enabled"))
	Register(hyprToggle("windows.motion_blur", "decoration.motion_blur.enabled"))
	Register(hyprToggle("windows.tearing", "general.allow_tearing"))
	// These are also in Omarchy's own menu, so they are changed its way: a line in Atmos's
	// file would make that menu do nothing.
	Register(Toggle{
		Name: "windows.animations", On: Every(polled), Keep: NoHistory,
		Read:  func(h *Host) (bool, error) { a, err := hyprOption(h, "animations.enabled"); return a.flag(), err },
		Write: func(h *Host, on bool) error { return h.Run("omarchy-toggle-animations", onOff(on)) },
	})
	Register(Toggle{
		Name: "windows.single_square", On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			a, err := hyprOption(h, "layout.single_window_aspect_ratio")
			return a.flag(), err
		},
		Write: func(h *Host, on bool) error {
			return h.Run("omarchy-hyprland-toggle", "single-window-aspect-ratio", onOff(on))
		},
	})
	Register(Choice{
		Name: "windows.corners", On: Every(polled), Keep: NoHistory, Options: []string{"theme", "sharp", "rounded"},
		Read:  func(h *Host) (string, error) { return line(h, "omarchy-hyprland-corners") },
		Write: func(h *Host, corners string) error { return h.Run("omarchy-hyprland-corners", corners) },
	})
	Register(Choice{
		Name: "windows.transparency", On: Files(polled, omarchyState+"toggles/hypr/"), Keep: NoHistory, Options: []string{"opaque", "transparent", "glassy"},
		// As the command finds out, which would take longer.
		Read: func(h *Host) (string, error) {
			for _, chosen := range []string{"opaque", "glassy"} {
				if h.Exists(h.Home(omarchyState + "toggles/hypr/window-" + chosen + ".lua")) {
					return chosen, nil
				}
			}
			return "transparent", nil
		},
		// It writes to the theme for the terminals, and waits for a change of the theme to end.
		Write: func(h *Host, transparency string) error {
			return slowly(h, "omarchy-hyprland-window-transparency", transparency)
		},
	})
	// What the corners come to, also if it is the theme or the user's own file that says so.
	Register(Level{
		Name: "windows.rounding", Unit: Pixels, Min: 0, Max: 100, On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (float64, error) { a, err := hyprOption(h, "decoration.rounding"); return a.number(), err },
	})
	Register(Choice{
		Name: "windows.layout", On: Every(polled), Keep: NoHistory, Options: layouts,
		Others: true, // Hyprland has more
		Read: func(h *Host) (string, error) {
			const chosen = omarchyState + "workspace-layouts/default.lua"
			if !h.Exists(h.Home(chosen)) {
				// Then it is Hyprland's own, which is quicker to ask than the script that would.
				if own, err := hyprOption(h, "general.layout"); err == nil && own.text() != "" {
					return own.text(), nil
				}
			}
			return lineOf(h, chosen, "omarchy-hyprland-workspace-layout-default")
		},
		Write: func(h *Host, layout string) error { return h.Run("omarchy-hyprland-workspace-layout-default", layout) },
	})
}

func opt(value, label string) Option { return Option{Value: value, Label: label} }

// slowly is Run for what repaints the whole desktop.
func slowly(h *Host, name string, args ...string) error {
	_, err := h.Do(Do{Name: name, Args: args, Within: time.Minute})
	return err
}

// stateLine is a file in Omarchy's state that holds one word or line.
func stateLine(h *Host, rel string) (string, error) {
	text, err := h.File(h.Home(omarchyState + rel))
	return strings.TrimSpace(string(text)), err
}

// setting reads a GNOME setting, which GTK apps follow.
func setting(h *Host, schema, key string) (string, error) {
	v, err := lineOf(h, ".config/dconf/user", "gsettings", "get", schema, key)
	return strings.Trim(v, "'"), err
}

func optionLines(h *Host, name string, args ...string) ([]Option, error) {
	out, err := h.Command(name, args...)
	var options []Option
	for l := range strings.Lines(out) {
		if l = strings.TrimSpace(l); l != "" {
			options = append(options, Option{Value: l, Label: l})
		}
	}
	return options, err
}

// titled turns tokyo-night into Tokyo Night, as Omarchy's menus do.
func titled(slug string) string {
	words := strings.FieldsFunc(slug, func(r rune) bool { return r == '-' || r == '_' || r == ' ' })
	for i, w := range words {
		words[i] = strings.ToUpper(w[:1]) + w[1:]
	}
	return strings.Join(words, " ")
}

// themes leaves out links to folders that are gone. Omarchy lists them, but can't apply them.
func themes(h *Host) ([]Option, error) {
	out, err := h.Command("omarchy-theme-list", "--folders")
	var options []Option
	for _, slug := range strings.Fields(out) {
		own := h.Home(".config/omarchy/themes/" + slug)
		_, gone := os.Readlink(h.Path(own))
		if gone == nil && !h.Exists(own) && !h.Exists(omarchyShare+"themes/"+slug) {
			continue
		}
		options = append(options, Option{Value: slug, Label: titled(slug)})
	}
	return options, err
}

var colorLine = regexp.MustCompile(`^\s*(\w+)\s*=\s*"([^"]+)"`)

func themeColors(h *Host) ([]Row, error) {
	text, err := h.File(h.Home(currentTheme + "colors.toml"))
	if err != nil {
		return nil, err
	}
	var rows []Row
	for _, c := range colorsIn(string(text)) {
		rows = append(rows, Row{"name": c[0], "value": c[1]})
	}
	return rows, nil
}

// colorsIn returns the names and values in a theme's colors.toml.
func colorsIn(text string) [][2]string {
	var out [][2]string
	for l := range strings.Lines(text) {
		if found := colorLine.FindStringSubmatch(l); found != nil {
			out = append(out, [2]string{found[1], found[2]})
		}
	}
	return out
}

// themePalettes leaves the colors of a theme out when it has no colors.toml. A theme of the
// user's own comes before one of the same name that Omarchy has, as it does for Omarchy.
func themePalettes(h *Host) ([]Row, error) {
	all, err := themes(h)
	if err != nil {
		return nil, err
	}
	var rows []Row
	for _, theme := range all {
		row := Row{"slug": theme.Value, "name": theme.Label, "dark": true, "own": addedThemes.has(h, theme.Value)}
		for _, dir := range []string{h.Home(".config/omarchy/themes/"), omarchyShare + "themes/"} {
			text, err := h.File(path.Join(dir, theme.Value, "colors.toml"))
			if err != nil {
				continue
			}
			for _, c := range colorsIn(string(text)) {
				switch c[0] {
				case "background", "foreground", "accent":
					row[c[0]] = c[1]
				case "mode":
					row["dark"] = c[1] != "light"
				}
			}
			break
		}
		rows = append(rows, row)
	}
	return rows, nil
}

var pictures = []string{".jpg", ".jpeg", ".png", ".webp", ".gif", ".mp4", ".webm"}

const introSwitch = "omarchy-theme-bg-intro"

var errNoWallpaper = Absent("the current wallpaper is missing")

// wallpaper is the picture in use, by the path that wallpapers gives it.
func wallpaper(h *Host) (string, error) {
	link := h.Path(h.Home(omarchyState + "current/background"))
	target, err := filepath.EvalSymlinks(link)
	if errors.Is(err, fs.ErrNotExist) {
		return "", errNoWallpaper
	}
	if err != nil {
		return "", err
	}
	return "/" + strings.TrimPrefix(strings.TrimPrefix(target, h.Path("/")), "/"), nil
}

// ownWallpapers is the folder of what the user has added to the theme in use.
func ownWallpapers(h *Host) (string, error) {
	theme, err := stateLine(h, "current/theme.name")
	return h.Home(".config/omarchy/backgrounds/" + theme), err
}

// wallpapers lists what comes with the theme, what the user has added to it, and the one in use.
func wallpapers(h *Host) ([]Option, error) {
	own, err := ownWallpapers(h)
	if err != nil {
		return nil, err
	}
	// Another can still be chosen when its file was deleted.
	now, err := wallpaper(h)
	if err != nil && !errors.Is(err, errNoWallpaper) {
		return nil, err
	}
	var options []Option
	for _, dir := range []string{h.Home(currentTheme + "backgrounds"), own} {
		names, err := h.List(dir)
		if err != nil {
			return nil, err
		}
		for _, name := range names {
			if slices.Contains(pictures, strings.ToLower(path.Ext(name))) {
				options = append(options, Option{Value: path.Join(dir, name), Label: pictureName(name)})
			}
		}
	}
	if now != "" && !slices.ContainsFunc(options, func(o Option) bool { return o.Value == now }) {
		options = append(options, Option{Value: now, Label: pictureName(now)})
	}
	return options, nil
}

// isPicture is whether a file that begins like this is a PNG, JPEG, WebP or GIF.
func isPicture(start []byte) bool {
	kinds := []string{"\x89PNG", "\xff\xd8\xff", "RIFF", "GIF8"}
	return slices.ContainsFunc(kinds, func(k string) bool { return bytes.HasPrefix(start, []byte(k)) })
}

// isVideo is whether it is a WebM, or an MP4, which names its kind after four bytes.
func isVideo(start []byte) bool {
	return bytes.HasPrefix(start, []byte("\x1a\x45\xdf\xa3")) || len(start) >= 8 && string(start[4:8]) == "ftyp"
}

// addWallpaper copies a picture or a video to the user's own for this theme, and shows it.
func addWallpaper(h *Host, file string) error {
	file, err := chosen(h, file)
	if err != nil {
		return err
	}
	info, err := os.Stat(h.Path(file))
	if err != nil {
		return err
	}
	if !info.Mode().IsRegular() || !slices.Contains(pictures, strings.ToLower(path.Ext(file))) || !showable(h.Path(file)) {
		return errors.New("choose a PNG, JPEG, WebP, or GIF picture, or an MP4 or WebM video")
	}
	own, err := ownWallpapers(h)
	if err != nil {
		return err
	}
	// One that is listed already needs no copy.
	if dir := path.Dir(file); dir != own && dir != h.Home(currentTheme+"backgrounds") {
		if file, err = h.CopyInto(own, file); err != nil {
			return err
		}
	}
	return slowly(h, "omarchy-theme-bg-set", file)
}

// switching is how long Omarchy may take to show another wallpaper. It lets what moves end first.
var switching = 10 * time.Second

// removeWallpaper puts one that the user has added in the trash. Another is shown first if need be.
func removeWallpaper(h *Host, file string) error {
	own, err := ownWallpapers(h)
	if err != nil {
		return err
	}
	if path.Dir(file) != own || !h.Exists(file) {
		return errors.New("only a wallpaper that you have added can be removed")
	}
	shown := func() bool {
		now, _ := filepath.EvalSymlinks(h.Path(h.Home(omarchyState + "current/background")))
		this, _ := filepath.EvalSymlinks(h.Path(file))
		return now == this
	}
	if shown() {
		now, err := wallpaper(h)
		if err != nil {
			return err
		}
		all, err := wallpapers(h)
		if err != nil {
			return err
		}
		other := slices.IndexFunc(all, func(o Option) bool { return o.Value != file && o.Value != now })
		if other < 0 {
			return errors.New("this is the only wallpaper of this theme")
		}
		if err := slowly(h, "omarchy-theme-bg-set", all[other].Value); err != nil {
			return err
		}
		for start := time.Now(); shown(); time.Sleep(50 * time.Millisecond) {
			if time.Since(start) > switching {
				return errors.New("the wallpaper is still in use, so it wasn't removed")
			}
		}
	}
	return slowly(h, "gio", "trash", file)
}

// showable is whether a file holds a picture or a video, whatever it is called.
func showable(file string) bool {
	f, err := os.Open(file)
	if err != nil {
		return false
	}
	defer f.Close()
	start := make([]byte, 12)
	n, _ := io.ReadFull(f, start)
	return isPicture(start[:n]) || isVideo(start[:n])
}

var pictureNumber = regexp.MustCompile(`^\d+-`)

// pictureGiven is the name of the one that an action was given.
func pictureGiven(_ *Host, a Args) string { return pictureName(a.Text("file")) }

func pictureName(file string) string {
	name := strings.TrimSuffix(path.Base(file), path.Ext(file))
	return titled(pictureNumber.ReplaceAllString(name, ""))
}

// tomlValue finds a key in a section of the simple TOML that Omarchy's shell reads.
func tomlValue(text, section, key string) (string, bool) {
	inside := false
	for l := range strings.Lines(text) {
		l = strings.TrimSpace(l)
		if strings.HasPrefix(l, "[") {
			inside = strings.HasPrefix(l, "["+section+"]")
			continue
		}
		name, value, ok := strings.Cut(l, "=")
		if inside && ok && strings.TrimSpace(name) == key {
			value, _, _ = strings.Cut(value, " #")
			return strings.Trim(strings.TrimSpace(value), `"`), true
		}
	}
	return "", false
}

// withTomlValue sets a key in a section, and adds either when it isn't there. What somebody noted beside the
// value stays.
func withTomlValue(text, section, key, value string) string {
	entry := key + " = " + value
	lines := strings.Split(strings.TrimRight(text, "\n"), "\n")
	inside, after := false, -1
	for i, l := range lines {
		l = strings.TrimSpace(l)
		if strings.HasPrefix(l, "[") {
			inside = strings.HasPrefix(l, "["+section+"]")
		}
		if !inside || l == "" {
			continue
		}
		if name, had, ok := strings.Cut(lines[i], "="); ok && strings.TrimSpace(name) == key {
			had, note, noted := strings.Cut(had, " #")
			space := had[:len(had)-len(strings.TrimLeft(had, " \t"))]
			lines[i] = name + "=" + space + value
			if noted {
				lines[i] += had[len(strings.TrimRight(had, " \t")):] + " #" + note
			}
			return strings.Join(lines, "\n") + "\n"
		}
		after = i + 1
	}
	if after < 0 {
		if text != "" {
			lines = append(lines, "")
		} else {
			lines = nil
		}
		return strings.Join(append(lines, "["+section+"]", entry), "\n") + "\n"
	}
	return strings.Join(slices.Insert(lines, after, entry), "\n") + "\n"
}
