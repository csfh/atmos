package words

import (
	"fmt"
	"math"
	"strconv"
	"strings"

	"github.com/csfh/atmos/backend/internal/metric"
)

// marks are what stands after a whole number of these units.
var marks = map[metric.Unit]string{
	metric.Percent: "%", metric.Celsius: " °C", metric.RPM: " RPM", metric.Pixels: " px", metric.Points: " pt",
	metric.Kelvin: " K", metric.PerSecond: "/s",
}

// decimals are the units with a number of them that is always the same, as they are written.
var decimals = map[metric.Unit]string{metric.Watts: "%.1f W", metric.Volts: "%.2f V"}

// scaled are the units that are written in others, by how much it is.
var scaled = map[metric.Unit]func(float64) string{
	metric.Bytes:          InMemory,
	metric.BytesPerSecond: func(v float64) string { return Storage(v) + "/s" },
	metric.Hertz:          hertz,
	metric.Seconds:        Duration,
	metric.Milliseconds:   milliseconds,
	metric.Count:          Count,
	metric.BitsPerSecond:  bits,
	metric.Moment:         Since,
}

// Number is a value of this unit.
func Number(unit metric.Unit, v float64) string {
	if write, ok := scaled[unit]; ok {
		return write(v)
	}
	if as, ok := decimals[unit]; ok {
		return fmt.Sprintf(as, v)
	}
	if with, ok := marks[unit]; ok {
		return whole(v) + with
	}
	return Short(v)
}

func milliseconds(v float64) string {
	if v < 10 {
		return fmt.Sprintf("%.1f ms", v)
	}
	return whole(v) + " ms"
}

func bits(v float64) string {
	if v >= 1e9 {
		return fmt.Sprintf("%.1f Gbit/s", v/1e9)
	}
	return fmt.Sprintf("%.1f Mbit/s", v/1e6)
}

func hertz(v float64) string {
	switch {
	case v >= 1e9:
		return fmt.Sprintf("%.2f GHz", v/1e9)
	case v >= 1e6:
		return whole(v/1e6) + " MHz"
	}
	return whole(v) + " Hz"
}

func whole(v float64) string { return strconv.FormatFloat(v, 'f', 0, 64) }

// Short has up to two decimals, and only those that say something.
func Short(v float64) string {
	// Adding zero turns -0 into 0.
	return strconv.FormatFloat(math.Round(v*100)/100+0, 'f', -1, 64)
}

// Count has its digits in threes from five on: 100, 4096, 524,288.
func Count(v float64) string {
	digits := whole(v)
	sign := ""
	if rest, negative := strings.CutPrefix(digits, "-"); negative {
		sign, digits = "-", rest
	}
	if len(digits) < 5 {
		return sign + digits
	}
	var out strings.Builder
	for i, c := range digits {
		if i > 0 && (len(digits)-i)%3 == 0 {
			out.WriteByte(',')
		}
		out.WriteRune(c)
	}
	return sign + out.String()
}
