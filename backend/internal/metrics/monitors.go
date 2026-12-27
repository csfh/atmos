package metrics

import . "github.com/csfh/atmos/backend/internal/metric"

type monitor struct {
	Name, Description, Make, Model string
	Width, Height, X, Y            float64
	RefreshRate, Scale             float64
	Transform                      int
	Disabled, Focused, VRR         bool
	AvailableModes                 []string
	MirrorOf                       string
}

// allMonitors is what Hyprland is asked for those that are turned off as well.
const allMonitors = "monitors all"

func monitors(h *Host) (all []monitor, err error) {
	err = h.Hyprland(allMonitors, &all)
	return all, err
}
