package metrics

import (
	"encoding/json"
	"fmt"
	"strings"

	_ "embed"
	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Offer(Action{Name: "displays.identify", Run: identify})
}

//go:embed identify.qml
var identifyQML string

// identify shows on every display what it is called.
func identify(h *Host, _ Args) (string, error) {
	all, err := monitors(h)
	if err != nil {
		return "", err
	}
	if !h.Has("qs") {
		// These are only on the display in use, which still is all there is to see with one.
		for _, m := range all {
			if err == nil && !m.Disabled {
				err = h.Run("hyprctl", "notify", "1", "4000", "0", "fontsize:40", m.Name+" "+m.title())
			}
		}
		return "", err
	}
	file := h.Home(".local/state/atmos/identify.qml")
	if err := h.Edit(file, func(string) (string, error) { return identifyQML, nil }); err != nil {
		return "", err
	}
	titles := map[string]string{}
	for _, m := range all {
		titles[m.Name] = m.title()
	}
	said, err := json.Marshal(titles)
	if err != nil {
		return "", err
	}
	variables := []string{"ATMOS_DISPLAYS=" + string(said)}
	// Without the theme's colors it has its own.
	colors, _ := themeColors(h)
	for _, c := range colors {
		if name := c.Text("name"); name == "background" || name == "foreground" {
			variables = append(variables, fmt.Sprintf("ATMOS_%s=%s", strings.ToUpper(name), c["value"]))
		}
	}
	// Pressed again while they are there, nothing more is shown.
	return "", h.LaunchWith(variables, "qs", "--no-duplicate", "--path", file)
}
