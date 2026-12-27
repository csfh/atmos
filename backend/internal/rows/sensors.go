package rows

import (
	"maps"
	"slices"

	"github.com/csfh/atmos/backend/internal/machine"
)

// sensor is what one sensor reads, of a metric that has a number for each.
type sensor struct {
	name string
	v    float64
}

// sensors are the numbers of a metric that has one for each sensor, in the order of their names, so that they stay in
// the same places as they are read.
func sensors(m machine.Machine, metric string) []sensor {
	values := m.Reading(metric).Values
	var out []sensor
	for _, name := range slices.Sorted(maps.Keys(values)) {
		if v, ok := values[name].(float64); ok {
			out = append(out, sensor{name, v})
		}
	}
	return out
}
