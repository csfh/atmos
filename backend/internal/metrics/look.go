package metrics

import (
	"strconv"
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
		Find: themes, Called: titled,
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
		Find: wallpapers, Called: pictureName,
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
			return h.Run(introSwitch, either(on, "enable", "disable"))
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
		Changes: func(_ *Host, a Args) (Effect, error) {
			return Effect{Of: pictureName(a.Text("file")), Undo: restored(a.Text("file"))}, nil
		},
		Run: func(h *Host, a Args) (string, error) { return "", removeWallpaper(h, a.Text("file")) },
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
		Write: func(h *Host, size float64) error { return slowly(h, "omarchy-display-text-size", decimal(size)) },
	})
}
