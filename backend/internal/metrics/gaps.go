package metrics

import (
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// gapOptions are what the shortcut changes, of what has a line in Atmos's file.
var gapOptions = []string{"general.gaps_in", "general.gaps_out", "general.border_size"}

func gapsRemovable(lines []string) []string {
	lines = slices.DeleteFunc(lines, func(l string) bool { return l == noGapsLine })
	ofGaps := func(l string) bool {
		return slices.ContainsFunc(gapOptions, func(option string) bool { return strings.HasSuffix(l, hyprMark+option) })
	}
	if slices.ContainsFunc(lines, ofGaps) {
		lines = append(lines, noGapsLine)
	}
	return lines
}

// removeGaps does what the shortcut does.
func removeGaps(h *Host, on bool) error {
	if _, err := Mend(h); err != nil {
		return err
	}
	return h.Run("omarchy-hyprland-toggle", noGaps, onOff(on))
}

// gapLevel is a size that has no effect while the gaps are removed. Who sets it wants to see it.
func gapLevel(name, option string, high float64) Level {
	level := hyprLevel(name, option, Pixels, 0, high, 1)
	set := level.Write
	level.Write = func(h *Host, v float64) error {
		if h.Exists(h.Home(noGapsFile)) {
			if err := removeGaps(h, false); err != nil {
				return err
			}
		}
		return set(h, v)
	}
	return level
}

func init() {
	Register(gapLevel("windows.gaps_in", gapOptions[0], 40))
	Register(gapLevel("windows.gaps_out", gapOptions[1], 60))
	Register(gapLevel("windows.border", gapOptions[2], 10))
	Register(Toggle{
		Name: "windows.no_gaps", On: Files(polled, omarchyState+"toggles/hypr/"), Keep: NoHistory,
		Read:  func(h *Host) (bool, error) { return h.Exists(h.Home(noGapsFile)), nil },
		Write: removeGaps,
	})
}
