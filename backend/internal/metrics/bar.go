package metrics

import (
	"strconv"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Choice{
		Name: "bar.position", Options: []string{"top", "bottom", "left", "right"}, On: configFile, Keep: NoHistory,
		Read:  func(h *Host) (string, error) { return lineOf(h, shellConfig, "omarchy-bar", "position") },
		Write: func(h *Host, side string) error { return h.Run("omarchy-bar", "position", side) },
	})
	Register(Choice{
		Name: "bar.background", Options: []string{"none", "glassy", "opaque"}, On: configFile, Keep: NoHistory,
		Read:  func(h *Host) (string, error) { return lineOf(h, shellConfig, "omarchy-bar", "background") },
		Write: func(h *Host, look string) error { return h.Run("omarchy-bar", "background", look) },
	})
	Register(Toggle{
		Name: "bar.visible", On: switchFiles, Keep: NoHistory,
		Read:  func(h *Host) (bool, error) { return !h.Exists(h.Home(omarchyState + "toggles/bar-off")), nil },
		Write: func(h *Host, on bool) error { return h.Run("omarchy-toggle-bar", onOff(!on)) }, // it asks about hiding
	})
	for name, key := range map[string]string{"bar.height": "size-horizontal", "bar.width": "size-vertical"} {
		usual := map[string]float64{"bar.height": 26, "bar.width": 28}[name]
		Register(Level{
			Name: name, Unit: Pixels, Min: 20, Max: 48, On: styleFiles, Keep: NoHistory,
			Read: func(h *Host) (float64, error) {
				// The user's file wins over the theme's.
				for _, file := range []string{shellStyle, currentTheme + "shell.toml"} {
					text, err := h.Text(h.Home(file))
					if v, ok := tomlValue(text, "bar", key); err == nil && ok {
						return strconv.ParseFloat(v, 64)
					} else if err != nil {
						return 0, err
					}
				}
				return usual, nil
			},
			Write: func(h *Host, v float64) error {
				return h.Edit(h.Home(shellStyle), func(text string) (string, error) {
					return withTomlValue(text, "bar", key, decimal(v)), nil
				})
			},
		})
	}
	// The command waits until the new one is there. Many plugins take it a while.
	Offer(Action{Name: "bar.restart", Run: func(h *Host, _ Args) (string, error) {
		_, err := h.Do(Do{Name: "omarchy-restart-shell", Within: 3 * time.Minute})
		return "", err
	}})
}
