package drawings

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
)

// RestartDue is whether the machine should be restarted, and whether that is known.
func RestartDue(m machine.Machine) (due, known bool) {
	of, _ := metric.Named("system.restart_needed")
	why, known := m.Text(of.Name)
	return known && why != of.Without, known
}
