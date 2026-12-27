package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// GraphicsDrivers are the drivers of the graphics cards. A driver that has a version of its own says it; a card with no
// driver is a problem.
func GraphicsDrivers(m machine.Machine) []view.Entry {
	return each(m, "hardware.graphics", func(r metric.Row) view.Entry {
		driver := r.Text("driver")
		none := driver == ""
		if none {
			driver = "No driver"
		}
		if version, ok := r["version"].(string); ok {
			driver += " " + version
		}
		return view.Entry{Key: r.Text("address"), Title: r.Text("name"), Value: driver, Alert: none}
	})
}
