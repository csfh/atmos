package view

import (
	"math"
	"slices"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/words"
)

// Scale is what values a slider has, and how they are written.
type Scale struct {
	Min  float64 `json:"min"`
	Max  float64 `json:"max"`
	Step float64 `json:"step"`
	// Usual is what it is unless somebody changes it, where that is known.
	Usual *float64 `json:"usual,omitempty"`
	// Stops are the only values to choose from, each as far along as the next, for what isn't even itself.
	Stops []float64    `json:"stops,omitempty"`
	Write words.Format `json:"write"`
}

// times to choose from, in seconds. Evenly spread over hours, the few minutes that most want would be next to nothing.
var times = []float64{0, 30, 60, 90, 120, 150, 180, 240, 300, 600, 900, 1200, 1800, 2700, 3600, 5400, 7200}

// Times is a scale of hours in seconds.
func Times(low, high, step float64) Scale {
	fits := func(v float64) bool { return v < low || v > high || math.Mod(v-low, step) != 0 }
	return Scale{Min: low, Max: high, Step: step, Stops: slices.DeleteFunc(slices.Clone(times), fits), Write: words.Format{Time: true}}
}

// Middle is the value to choose that is halfway along.
func (s Scale) Middle() float64 {
	if len(s.Stops) > 0 {
		return s.Stops[int(math.Round(float64(len(s.Stops)-1)/2))]
	}
	return s.Snap((s.Min + s.Max) / 2)
}

// Snap is the nearest value that it can have.
func (s Scale) Snap(v float64) float64 {
	v = s.Min + math.Round((v-s.Min)/s.Step)*s.Step
	// Without this steps of 0.1 end in 0.30000000000000004.
	return math.Round(min(max(v, s.Min), s.Max)*1e4) / 1e4
}

// ScaleOf is that of a level.
func ScaleOf(m metric.Metric) Scale {
	if m.Unit == metric.Seconds && m.Max >= 3600 {
		s := Times(m.Min, m.Max, m.Step)
		s.Usual, s.Write = m.Usual, words.FormatOf(m)
		return s
	}
	return Scale{Min: m.Min, Max: m.Max, Step: m.Step, Usual: m.Usual, Write: words.FormatOf(m)}
}
