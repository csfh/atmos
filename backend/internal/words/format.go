package words

import (
	"math"
	"strconv"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Format is how the values of a slider are written. A client gets it to write them itself while one is moved.
type Format struct {
	// Time is one in seconds, which is written in hours and minutes.
	Time bool `json:"time,omitempty"`
	// Times is what it is multiplied with first, or 0 for nothing.
	Times float64 `json:"times,omitempty"`
	// Decimals is how many it has. Short leaves out those that say nothing.
	Decimals int  `json:"decimals,omitempty"`
	Short    bool `json:"short,omitempty"`
	// Threes is one with its digits in threes from five on.
	Threes bool `json:"threes,omitempty"`
	// Unit stands after it, with the space that it needs.
	Unit string `json:"unit,omitempty"`
	// Zero is what 0 is called, if it has a name.
	Zero string `json:"zero,omitempty"`
}

// Write is a number as this says.
func (f Format) Write(v float64) string {
	if v == 0 && f.Zero != "" {
		return f.Zero
	}
	if f.Times != 0 {
		v *= f.Times
	}
	switch {
	case f.Time:
		return Duration(v)
	case f.Threes:
		return Count(v) + f.Unit
	case f.Short:
		power := math.Pow10(f.Decimals)
		// Adding zero turns -0 into 0.
		return strconv.FormatFloat(math.Round(v*power)/power+0, 'f', -1, 64) + f.Unit
	}
	power := math.Pow10(f.Decimals)
	if math.Round(v*power) == 0 {
		v = 0 // and not -0
	}
	return strconv.FormatFloat(v, 'f', f.Decimals, 64) + f.Unit
}

// after are the units of sliders, as they stand after a number.
var after = map[metric.Unit]string{
	metric.Percent: "%", metric.Celsius: " °C", metric.Milliseconds: " ms", metric.Pixels: " px", metric.Points: " pt",
	metric.Kelvin: " K", metric.PerSecond: "/s", metric.Watts: " W",
}

// zeros are what 0 is called for some, and formats are those that aren't written like others of their unit.
var (
	zeros = map[string]string{
		"idle.dim": "Never", "idle.lock": "Never", "idle.screensaver": "Never", "idle.suspend": "Never",
		"input.hide_pointer": "Never",
		// It is a number of bytes then, which the kernel doesn't have as a share.
		"tweaks.dirty_ratio": "Fixed", "tweaks.dirty_background": "Fixed",
	}
	formats = map[string]Format{
		"accessibility.zoom":           {Decimals: 2, Short: true, Unit: "×"},
		"input.scroll_factor":          {Decimals: 2, Short: true, Unit: "×"},
		"input.touchpad_scroll_factor": {Decimals: 2, Short: true, Unit: "×"},
		"input.sensitivity":            {Decimals: 2},
		"windows.inactive_opacity":     {Times: 100, Unit: "%"},
	}
)

// FormatOf is that of a level.
func FormatOf(m metric.Metric) Format {
	if f, ok := formats[m.Name]; ok {
		return f
	}
	f := Format{Unit: after[m.Unit], Zero: zeros[m.Name]}
	switch m.Unit {
	case metric.Seconds:
		f.Time = true
	case metric.Count:
		f.Threes = true
	case metric.Factor:
		f.Decimals, f.Short = 2, true
	}
	return f
}
