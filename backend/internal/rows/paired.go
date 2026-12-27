package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Paired are the devices that are paired with this machine, which can be connected to or forgotten.
func Paired(m machine.Machine) []view.Entry {
	return each(m, "bluetooth.devices", func(r metric.Row) view.Entry {
		address := r.Text("address")
		state, verb, action := "Not connected", "Connect", "bluetooth.connect"
		if r.Flag("connected") {
			state, verb, action = "Connected", "Disconnect", "bluetooth.disconnect"
		}
		battery := ""
		if b, ok := r["battery"].(float64); ok {
			battery = words.Number(metric.Percent, b) + " battery"
		}
		forget := confirmed("Forget", "You will need to pair this device again to use it.",
			view.Run("bluetooth.forget", view.Args{"address": address}, address))
		return view.Entry{
			Key: address, Title: r.Text("name"), Mark: view.Device(r.Text("kind")),
			Detail:  view.Details(state, battery),
			Buttons: []view.Button{press(verb, view.Run(action, view.Args{"address": address}, address))},
			Asides:  []view.Button{forget},
		}
	})
}
