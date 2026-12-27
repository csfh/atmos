package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Devices are the keyboards, mice and the like that are plugged in.
func Devices(m machine.Machine) []view.Entry {
	return each(m, "input.devices", func(r metric.Row) view.Entry {
		kind := r.Text("kind")
		return view.Entry{Key: r.Text("id"), Title: r.Text("name"), Value: kind, Mark: view.Device(kind)}
	})
}
