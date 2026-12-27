package words

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestUnitsAreWrittenOneWay(t *testing.T) {
	for _, c := range []struct {
		unit  metric.Unit
		value float64
		want  string
	}{
		{metric.Percent, 12.4, "12%"},
		{metric.Count, 60, "60"},
		{metric.Count, 4096, "4096"},
		{metric.Count, 524_288, "524,288"},
		{metric.Count, -1_048_576, "-1,048,576"},
		{metric.Bytes, 512, "512 B"},
		{metric.Bytes, 106_744_881_152, "99.4 GB"},
		{metric.Bytes, 0, "0 B"},
		{metric.Bytes, 999, "999 B"},
		{metric.Bytes, 1000, "1.0 KB"},
		{metric.Bytes, 99.96 * 1024, "100 KB"},
		{metric.Bytes, 999.4 * 1024, "999 KB"},
		{metric.Bytes, 999.6 * 1024, "1.0 MB"},
		{metric.Bytes, 1024 * 1024, "1.0 MB"},
		{metric.Bytes, 5000 * 1024 * 1024 * 1024 * 1024, "5000 TB"},
		{metric.BytesPerSecond, 1500, "1.5 KB/s"},
		{metric.BytesPerSecond, 999.6e3, "1.0 MB/s"},
		{metric.Hertz, 5_100_000_000, "5.10 GHz"},
		{metric.Celsius, 41.6, "42 °C"},
		{metric.Seconds, 0, "0 s"},
		{metric.Seconds, 300, "5 min"},
		{metric.Seconds, 4800, "1 h 20 min"},
		{metric.Seconds, 86_460, "1 d"},
		{metric.Factor, 1.25, "1.25"},
		{metric.Factor, 2, "2"},
	} {
		if got := Number(c.unit, c.value); got != c.want {
			t.Errorf("Number(%v, %v) = %q, want %q", c.unit, c.value, got, c.want)
		}
	}
}
