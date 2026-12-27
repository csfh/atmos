package charts

import (
	"cmp"
	"fmt"
	"maps"
	"slices"
	"strings"
)

// most is how many lines can be told apart.
const most = 4

// point is one of a history: when it begins, and then the average, the lowest and the highest.
type point = [4]float64

type line struct {
	name   string
	points []point
}

func (l line) peak() float64 {
	peak := l.points[0][3]
	for _, p := range l.points {
		peak = max(peak, p[3])
	}
	return peak
}

// drawn are the lines with the highest peaks, as many as can be told apart, by name so that each keeps its color; and
// which ones these are, if not all. Where there are too many, what isn't measured any more, such as a sensor that was
// unplugged or has another name now, makes room for what is.
func drawn(metric string, points map[string][]point, measured func(name string) bool) ([]line, string) {
	var lines []line
	for _, name := range slices.Sorted(maps.Keys(points)) {
		if len(points[name]) > 0 {
			lines = append(lines, line{name, points[name]})
		}
	}
	if metric == "sensors.fans" {
		// A mainboard has more connectors than fans.
		lines = preferred(lines, func(l line) bool { return l.peak() > 0 })
	}
	if len(lines) > most {
		lines = preferred(lines, func(l line) bool { return measured(l.name) })
	}
	all := len(lines)
	if all <= most {
		return lines, ""
	}
	slices.SortStableFunc(lines, func(a, b line) int { return cmp.Compare(b.peak(), a.peak()) })
	which := fmt.Sprintf("The %d highest of %d", most, all)
	if metric == "sensors.temperature" {
		lines, which = hottest(lines)
	}
	lines = lines[:min(len(lines), most)]
	slices.SortFunc(lines, func(a, b line) int { return strings.Compare(a.name, b.name) })
	return lines, which
}

// preferred are the lines that are so, or all of them if none is.
func preferred(lines []line, is func(line) bool) []line {
	if !slices.ContainsFunc(lines, is) {
		return lines
	}
	return slices.DeleteFunc(lines, func(l line) bool { return !is(l) })
}

// hottest is the first sensor of each device, from the hottest on. Those of one device go up and down together.
func hottest(lines []line) ([]line, string) {
	names := make([]string, len(lines))
	for i, l := range lines {
		names[i] = l.name
	}
	told := map[string]bool{}
	lines = slices.DeleteFunc(lines, func(l line) bool {
		of := device(l.name, names)
		defer func() { told[of] = true }()
		return told[of]
	})
	if len(lines) > most {
		return lines, fmt.Sprintf("The %d hottest of %d devices", most, len(lines))
	}
	return lines, "The hottest sensor of each device"
}
