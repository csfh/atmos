package metrics

import (
	"slices"
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
)

// A television has the same size at many rates. Each size is there once, at the rate that is nearest to that now.
func TestSizesAndRatesAreChosenApart(t *testing.T) {
	m := monitor{Width: 3840, Height: 2160, RefreshRate: 59.94, AvailableModes: []string{
		"3840x2160@120.00Hz", "3840x2160@59.94Hz", "1920x1080@120.00Hz", "1920x1080@60.00Hz", "1920x1080@24.00Hz", "odd",
	}}
	if got, want := labelled(m.resolutions()), []string{"3840x2160@59.94: 3840 × 2160", "1920x1080@60: 1920 × 1080"}; !slices.Equal(got, want) {
		t.Errorf("%q", got)
	}
	if got, want := labelled(m.rates()), []string{"3840x2160@120: 120 Hz", "3840x2160@59.94: 59.94 Hz"}; !slices.Equal(got, want) {
		t.Errorf("%q", got)
	}
}

func TestARateAloneIsToldAsOne(t *testing.T) {
	size := metric.Words{Was: "a size", Now: "another"}
	if got := onlyRate("3840x2160@59.94", "3840x2160@120", size); got != (metric.Words{What: "Refresh rate", Was: "59.94 Hz", Now: "120 Hz"}) {
		t.Errorf("%+v", got)
	}
	if got := onlyRate("3840x2160@60", "1920x1080@120", size); got != size {
		t.Errorf("a new size is told as %+v", got)
	}
}
