package rows

import (
	"math"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Fans are what each fan turns at, and "Stopped" for one that doesn't turn.
func Fans(m machine.Machine) []view.Entry {
	var out []view.Entry
	for _, s := range sensors(m, "sensors.fans") {
		value := "Stopped"
		if s.v != 0 {
			value = words.Number(metric.RPM, s.v)
		}
		out = append(out, view.Entry{Key: s.name, Title: s.name, Value: value, Weight: math.Round(s.v)})
	}
	return out
}
