package rows

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Nearby are the devices that are in reach to be paired. Few know what a "JBL 3" is, but it may well say it itself.
func Nearby(m machine.Machine) []view.Entry {
	return each(m, "bluetooth.nearby", func(r metric.Row) view.Entry {
		address, name, kind := r.Text("address"), r.Text("name"), r.Text("kind")
		about := kind
		if strings.Contains(strings.ToLower(name), strings.ToLower(kind)) {
			about = ""
		}
		return view.Entry{
			Key: address, Title: name, Detail: view.Details(about), Mark: view.Device(kind),
			Buttons: []view.Button{press("Pair", view.Run("bluetooth.pair", view.Args{"address": address}, address))},
		}
	})
}
