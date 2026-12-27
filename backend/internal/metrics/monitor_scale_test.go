package metrics

import (
	"slices"
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
)

// labelled are options as `value: label`.
func labelled(all []metric.Option) []string {
	out := make([]string, len(all))
	for i, o := range all {
		out[i] = o.Value + ": " + o.Label
	}
	return out
}

// A scale tells how much fits on the display as it stands. One that was set by hand may leave a part of a point.
func TestScalesTellHowMuchFits(t *testing.T) {
	for _, c := range []struct {
		m    monitor
		want []string
	}{
		{monitor{Width: 3840, Height: 2160, Scale: 2}, []string{
			"1: 1× (3840 × 2160)", "1.25: 1.25× (like 3072 × 1728)", "1.5: 1.5× (like 2560 × 1440)", "1.6: 1.6× (like 2400 × 1350)",
			"2: 2× (like 1920 × 1080)", "2.5: 2.5× (like 1536 × 864)", "3: 3× (like 1280 × 720)", "4: 4× (like 960 × 540)",
		}},
		{monitor{Width: 1920, Height: 1080, Scale: 1.5, Transform: 1}, []string{
			"1: 1× (1080 × 1920)", "1.25: 1.25× (like 864 × 1536)", "1.5: 1.5× (like 720 × 1280)", "1.6: 1.6× (like 675 × 1200)",
			"2: 2× (like 540 × 960)", "2.5: 2.5× (like 432 × 768)", "3: 3× (like 360 × 640)",
		}},
		{monitor{Width: 1000, Height: 700, Scale: 1.1}, []string{"1: 1× (1000 × 700)", "1.1: 1.1×", "1.25: 1.25× (like 800 × 560)"}},
	} {
		if got := labelled(c.m.scaling()); !slices.Equal(got, c.want) {
			t.Errorf("%v: %q", c.m, got)
		}
	}
}
