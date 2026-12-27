package metrics

import (
	"os"
	"path"
	"regexp"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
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
}

// themes leaves out links to folders that are gone. Omarchy lists them, but can't apply them.
func themes(h *Host) ([]Option, error) {
	out, err := h.Command("omarchy-theme-list", "--folders")
	var options []Option
	for slug := range strings.FieldsSeq(out) {
		own := h.Home(ownThemes + slug)
		_, err := os.Readlink(h.Path(own))
		if isLink := err == nil; isLink && !h.Exists(own) && !h.Exists(omarchyShare+"themes/"+slug) {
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
		for _, dir := range []string{h.Home(ownThemes), omarchyShare + "themes/"} {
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
