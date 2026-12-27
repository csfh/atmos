package metrics

import . "github.com/csfh/atmos/backend/internal/metric"

func init() {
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
