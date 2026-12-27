package rows

import (
	"math"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Temperatures are what each sensor measures, and how hot it may get, for those that say so. One that is as hot as
// that is a problem.
func Temperatures(m machine.Machine) []view.Entry {
	limits := sensors(m, "sensors.limits")
	known := map[string]float64{}
	for _, l := range limits {
		known[l.name] = l.v
	}
	var out []view.Entry
	for _, s := range sensors(m, "sensors.temperature") {
		e := view.Entry{Key: s.name, Title: s.name, Value: words.Number(metric.Celsius, s.v), Weight: math.Round(s.v)}
		// On some machines none of the sensors says how hot it may get.
		if len(limits) > 0 {
			limit, has := known[s.name]
			amount := ""
			if has {
				amount = words.Number(metric.Celsius, limit)
			}
			e.Amount, e.Alert = &amount, has && s.v >= limit
		}
		out = append(out, e)
	}
	return out
}
