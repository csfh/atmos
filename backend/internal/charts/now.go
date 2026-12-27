package charts

import (
	"fmt"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/words"
)

// Now is what each line of a chart is at the moment, by its name.
func Now(m machine.Machine, name string) map[string]string {
	of, _ := metric.Named(name)
	out := map[string]string{}
	for line, value := range m.Reading(name).Values {
		out[line] = words.Value(of, value, m.Home)
	}
	return out
}

// Fully is what a chart is measured by, where it has no end of its own as a share has.
func Fully(m machine.Machine, name string) string {
	if threads, ok := m.Number("cpu.threads"); ok && name == "system.load" {
		return fmt.Sprintf("Fully busy at %v", threads)
	}
	return ""
}
