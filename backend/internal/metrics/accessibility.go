package metrics

import (
	"fmt"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Toggle{
		Name: "accessibility.reduce_motion", On: settingsFile, Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			v, err := setting(h, desktop, "enable-animations")
			return v == "false", err
		},
		Write: func(h *Host, on bool) error {
			return h.Run("gsettings", "set", desktop, "enable-animations", fmt.Sprint(!on))
		},
	})
	Register(Toggle{
		Name: "accessibility.high_contrast", On: settingsFile, Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			v, err := setting(h, "org.gnome.desktop.a11y.interface", "high-contrast")
			return v == "true", err
		},
		Write: func(h *Host, on bool) error {
			return h.Run("gsettings", "set", "org.gnome.desktop.a11y.interface", "high-contrast", fmt.Sprint(on))
		},
	})
	Register(Level{
		Name: "accessibility.cursor_size", Unit: Pixels, Min: 16, Max: 96, Step: 8, On: settingsFile, Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			v, err := setting(h, desktop, "cursor-size")
			if err != nil {
				return 0, err
			}
			var size float64
			_, err = fmt.Sscan(v, &size)
			return size, err
		},
		Write: func(h *Host, size float64) error {
			theme, err := setting(h, desktop, "cursor-theme")
			if err != nil {
				return err
			}
			// Three places: GTK apps, what starts from now on, and the pointer on screen.
			if err := h.Run("gsettings", "set", desktop, "cursor-size", decimal(size)); err != nil {
				return err
			}
			code := fmt.Sprintf(`hl.env("XCURSOR_SIZE", %q) hl.env("HYPRCURSOR_SIZE", %q)`, decimal(size), decimal(size))
			if err := configure(h, "cursor.size", code, nil); err != nil {
				return err
			}
			return h.Run("hyprctl", "setcursor", theme, decimal(size))
		},
	})
	Register(hyprLevel("accessibility.zoom", "cursor.zoom_factor", Factor, 1, 5, 0.25))
}
