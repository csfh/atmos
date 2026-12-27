package metrics

import . "github.com/csfh/atmos/backend/internal/metric"

func init() {
	setDisplay("displays.set_rotation", "rotation", "omarchy-hyprland-monitor-rotate", monitor.rotation, func(monitor) []string { return rotations }, turnName, nil)
}

func (m monitor) rotation() string {
	return rotations[m.Transform&3]
}

// rotations are by how many degrees a display can be turned.
var rotations = []string{"0", "90", "180", "270"}

func turnName(degrees string) string { return either(degrees == "0", "None", degrees+"°") }

func turns() []Option {
	all := make([]Option, len(rotations))
	for i, degrees := range rotations {
		all[i] = Option{Value: degrees, Label: turnName(degrees)}
	}
	return all
}
