package drawings

import (
	"math"
	"slices"

	"github.com/csfh/atmos/backend/internal/machine"
)

// lately is how far back the line of what went on recently goes, and recentStep what one point of it stands for, in
// milliseconds. atmosd reads the processor this often while no window is open.
const (
	lately     = 120_000
	recentStep = 10_000
)

// leastTop is the least that the top of such a line stands for, so that an idle machine draws a low line rather than
// noise.
const leastTop = 20

// Recent is how something went lately.
type Recent struct {
	Label string `json:"label"`
	// Line are its points, the latest first: how far each is from the left to the right and from the bottom to the top,
	// from 0 to 1. Without enough of them it begins further in, so its pace never changes.
	Line [][2]float64 `json:"line,omitempty"`
}

// recently draws the last minutes of what goes from 0 to 100. A single point says nothing about how it went.
func recently(label string, samples []machine.Sample) *Recent {
	points := evened(samples)
	if len(points) < 2 {
		return &Recent{Label: label}
	}
	return &Recent{Label: label, Line: trail(points)}
}

// evened has one point for each step of time, the average of what was read in it. What atmosd read before a window was
// open is like that already, and every second drawn by itself would be a jagged end on a smooth line. The newest is the
// average of the last such time, so that it doesn't jump as a step begins.
func evened(samples []machine.Sample) []machine.Sample {
	if len(samples) == 0 {
		return nil
	}
	average := func(of []machine.Sample) float64 {
		sum := 0.0
		for _, s := range of {
			sum += s[1]
		}
		return sum / float64(len(of))
	}
	step := func(s machine.Sample) float64 { return math.Floor(s[0] / recentStep) }
	var points []machine.Sample
	for rest := samples; len(rest) > 0; {
		of := rest
		if next := slices.IndexFunc(rest, func(s machine.Sample) bool { return step(s) != step(rest[0]) }); next > 0 {
			of = rest[:next]
		}
		rest = rest[len(of):]
		// The middle of what was read, not of the step, as it may have begun late.
		points = append(points, machine.Sample{(of[0][0] + of[len(of)-1][0]) / 2, average(of)})
	}
	newest := samples[len(samples)-1][0]
	last := slices.IndexFunc(samples, func(s machine.Sample) bool { return newest-s[0] < recentStep })
	points[len(points)-1] = machine.Sample{newest, average(samples[last:])}
	return points
}

// trail is the line through these points from its right end, where the newest is.
func trail(points []machine.Sample) [][2]float64 {
	newest, top := points[len(points)-1][0], float64(leastTop)
	for _, p := range points {
		top = max(top, p[1])
	}
	top *= 1.2
	var line [][2]float64
	for _, p := range slices.Backward(points) {
		to := [2]float64{1 - (newest-p[0])/lately, p[1] / top}
		if to[0] >= 0 {
			line = append(line, to)
			continue
		}
		// This one is older than the line is long, which begins where it comes in.
		if from := line[len(line)-1]; from[0] > 0 {
			line = append(line, [2]float64{0, to[1] + (from[1]-to[1])*-to[0]/(from[0]-to[0])})
		}
		break
	}
	return line
}
