package metrics

import (
	"os"
	"path"
	"regexp"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// themes leaves out links to folders that are gone. Omarchy lists them, but can't apply them.
func themes(h *Host) ([]Option, error) {
	out, err := h.Command("omarchy-theme-list", "--folders")
	var options []Option
	for slug := range strings.FieldsSeq(out) {
		own := h.Home(".config/omarchy/themes/" + slug)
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
