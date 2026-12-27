package pages

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
)

// service is what there is to tell of atmosd itself.
func service(m machine.Machine) view.Service {
	log := view.Run("atmos.show_log", nil)
	out := view.Service{
		Title: "The Atmos service is running",
		About: "Reads this machine for these pages and makes your changes.",
		Hint:  "Also while Atmos is closed.",
		Log:   view.Button{Label: "Show the service log", Does: &log},
	}
	const recording = "history.collecting"
	if on := flag(m, recording); on != nil {
		out.Record = &view.Switch{
			Label: "Record history in the background", On: *on,
			Turns: view.Set(recording, !*on), Back: view.Set(recording, *on),
		}
	}
	return out
}
