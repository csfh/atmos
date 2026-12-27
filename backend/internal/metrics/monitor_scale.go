package metrics

import (
	"fmt"
	"math"
	"slices"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	setDisplay("displays.set_scale", "scale", "omarchy-hyprland-monitor-scaling", monitor.scale, monitor.scaleNames, func(scale string) string { return scale + "×" }, nil)
}

func (m monitor) scale() string { return decimal(round(m.Scale, 2)) }

// scaleSteps is how many steps there are between two whole scales. Hyprland has no others.
const scaleSteps = 120

func scaleOf(steps int) string { return decimal(round(float64(steps)/scaleSteps, 2)) }

// scales lists the usual scales in those steps, each moved to the next one that gives the screen whole pixels,
// which is what Omarchy's command does with it too. The one in use is always there.
func (m monitor) scales() []int {
	now := int(math.Round(m.Scale * scaleSteps))
	found := []int{now}
	sides := gcd(int(m.Width)*scaleSteps, int(m.Height)*scaleSteps)
	for _, s := range []float64{1, 1.25, 1.5, 1.6, 2, 2.5, 3, 4} {
		k := int(math.Round(s * scaleSteps))
		for k < sides && sides%k != 0 {
			k++
		}
		same := func(had int) bool { return scaleOf(had) == scaleOf(k) }
		if k <= sides && k <= 4*scaleSteps && m.Width*scaleSteps/float64(k) >= 640 && !slices.ContainsFunc(found, same) {
			found = append(found, k)
		}
	}
	slices.Sort(found)
	return found
}

// scaleNames are the scales by the names that they are chosen by.
func (m monitor) scaleNames() []string {
	var names []string
	for _, k := range m.scales() {
		names = append(names, scaleOf(k))
	}
	return names
}

// scaling has each scale with how much then fits on the display, in whole points as it stands: "1.25× (like 1536 ×
// 864)". One that was set elsewhere may leave a part of a point, and is by itself.
func (m monitor) scaling() []Option {
	w, h := int(m.Width)*scaleSteps, int(m.Height)*scaleSteps
	if m.Transform%2 == 1 {
		w, h = h, w
	}
	all := []Option{}
	for _, k := range m.scales() {
		one := Option{Value: scaleOf(k), Label: scaleOf(k) + "×"}
		if k > 0 && w%k == 0 && h%k == 0 {
			one.Label += fmt.Sprintf(" (%s%d × %d)", either(k == scaleSteps, "", "like "), w/k, h/k)
		}
		all = append(all, one)
	}
	return all
}
