package charts

import (
	"math"
	"slices"

	"github.com/csfh/atmos/backend/internal/metric"
)

// floors are how far a scale goes at least. A line of noise isn't news: below these an idle machine draws low.
var floors = map[metric.Unit]float64{metric.BytesPerSecond: 1e6, metric.Celsius: 60, metric.RPM: 1000, metric.Watts: 20}

// scale is the value at the top of a chart. Shares go to 100, so that half full looks half full.
func scale(unit metric.Unit, lines []line) float64 {
	if unit == metric.Percent {
		return 100
	}
	peak := 0.0
	for _, l := range lines {
		peak = max(peak, l.peak())
	}
	floor, ok := floors[unit]
	if !ok {
		floor = 1
	}
	return roundUp(unit, max(peak*1.05, floor))
}

// thousands are how many of these units are one of the next, for those that are written in others.
var thousands = map[metric.Unit]float64{
	metric.Bytes: 1024, metric.BytesPerSecond: 1000, metric.Hertz: 1000, metric.BitsPerSecond: 1000,
}

// roundUp is the next round number, in the unit that it is written in.
func roundUp(unit metric.Unit, value float64) float64 {
	thousand, one := thousands[unit], 1.0
	for thousand > 0 && value/one > 1000 {
		one *= thousand
	}
	ten := math.Pow(10, math.Floor(math.Log10(value/one)))
	steps := []float64{1, 2, 3, 4, 5, 6, 8, 10}
	if ten >= 10 {
		// The scale also shows half of it, which below ten would be an odd number for these.
		steps = slices.Insert(steps, 1, 1.2, 1.6)
	}
	for _, n := range steps {
		step := n * ten * one
		if thousand > 0 && n*ten > 999 {
			// A thousand of one unit is written as one of the next, so it has to be that.
			step = thousand * one
		}
		if step >= value*0.999 {
			return step
		}
	}
	return value
}
