package charts

import (
	"math"
	"strconv"
	"strings"
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
)

const megabyte = 1e6

// The top of a scale and the middle of it.
func TestAScaleHasRoundNumbers(t *testing.T) {
	for _, c := range []struct {
		unit        metric.Unit
		value       float64
		top, middle string
	}{
		{metric.Percent, 100, "100%", "50%"},
		{metric.Celsius, 60, "60 °C", "30 °C"},
		{metric.Celsius, 97, "100 °C", "50 °C"},
		{metric.Factor, 1, "1", "0.5"},
		{metric.Factor, 46.2, "50", "25"},
		{metric.Watts, 20, "20 W", "10 W"},
		{metric.RPM, 4300, "5000 RPM", "2500 RPM"},
		{metric.BytesPerSecond, megabyte, "1 MB/s", "500 KB/s"},
		{metric.BytesPerSecond, 2.3 * megabyte, "3 MB/s", "1.5 MB/s"},
		{metric.BytesPerSecond, 1010 * megabyte, "2 GB/s", "1 GB/s"},
		{metric.BytesPerSecond, 924 * megabyte, "1 GB/s", "500 MB/s"},
	} {
		top := roundUp(c.unit, c.value)
		if top < c.value*0.999 || top > c.value*2 {
			t.Errorf("%v goes up to %v", c.value, top)
		}
		if got := []string{tick(c.unit, top), tick(c.unit, top/2)}; got[0] != c.top || got[1] != c.middle {
			t.Errorf("for %v it says %q, and not %q and %q", c.value, got, c.top, c.middle)
		}
	}
}

// What is written on a scale is the number that it is at.
func TestAScaleSaysWhereItIs(t *testing.T) {
	ones := map[string]float64{"KB/s": 1e3, "MB/s": megabyte, "GB/s": 1e3 * megabyte}
	for i := 1; i < 4000; i++ {
		value := float64(i*i) * 999
		top := roundUp(metric.BytesPerSecond, value)
		said := tick(metric.BytesPerSecond, top)
		number, unit, _ := strings.Cut(said, " ")
		written, err := strconv.ParseFloat(number, 64)
		if err != nil || math.Abs(written*ones[unit]/top-1) > 1e-9 {
			t.Errorf("%s for %v", said, value)
		}
	}
}
