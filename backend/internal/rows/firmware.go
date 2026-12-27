package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Firmware is the firmware of the parts of the machine, with the version it can be updated to.
func Firmware(m machine.Machine) []view.Entry {
	return each(m, "drivers.firmware", func(r metric.Row) view.Entry {
		e := view.Entry{Key: r.Text("id"), Title: r.Text("name")}
		if available := r.Text("available"); available != "" {
			return asUpdate(e, r.Text("version"), available)
		}
		return asVersion(e, r.Text("version"))
	})
}
