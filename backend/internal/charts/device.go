package charts

import "strings"

const mainboard = "Mainboard"

// device is what a sensor is of: "AMD Radeon RX 6900 XT hot spot" is of the one that has the rest of its name. Those of
// a mainboard all say what they are near.
func device(sensor string, all []string) string {
	of := func(device string) bool { return strings.HasPrefix(sensor, device+" ") }
	shortest := ""
	for _, name := range all {
		if of(name) && (shortest == "" || len(name) < len(shortest)) {
			shortest = name
		}
	}
	switch {
	case shortest != "":
		return shortest
	case of(mainboard):
		return mainboard
	}
	return sensor
}
