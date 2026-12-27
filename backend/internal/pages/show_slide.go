package pages

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// slideOf is the slider of a level of the machine.
func slideOf(m machine.Machine, of metric.Metric, label string, value float64) *view.Slide {
	resting, why := rests(m, of.Name)
	return view.Slide{
		Name: label, Value: &value, Scale: view.ScaleOf(of),
		Does: view.Set(of.Name, nil), Into: "value", Rests: resting, Why: why,
	}.Typed()
}
