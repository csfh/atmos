package metrics

// Atmos keeps the Hyprland settings it changes in a file of its own, one line for each. It is
// loaded last, so it wins over Omarchy's and the user's, and `atmos reset` removes it whole.
const (
	hyprFile    = ".config/hypr/atmos.lua"
	hyprMain    = ".config/hypr/hyprland.lua"
	hyprRequire = `require("hypr.atmos")`
	hyprHeader  = "-- Settings changed in Atmos. `atmos reset` takes them back.\n"
	hyprMark    = " -- atmos:"
	hyprWithout = " -- without Atmos: "
)

// Omarchy has a shortcut that removes the gaps, with a file that it loads before Atmos's. Lines there for what it
// changes would win over it, so it is loaded once more after them.
const (
	noGaps     = "window-no-gaps"
	noGapsFile = omarchyState + "toggles/hypr/" + noGaps + ".lua"
	noGapsLine = `pcall(dofile, os.getenv("HOME") .. "/` + noGapsFile + `")` + hyprMark + "general.no_gaps"
)
