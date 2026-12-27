package pages

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
)

// here is what is to be known of a setting on a machine like this one, in place of what is said on others.
func here(m machine.Machine, setting string) string {
	switch setting {
	case "graphics.desktop_card":
		// There is nothing to change with a single card.
		return when(there(m, setting), "Changes apply after you log in again.")
	case "power.profile":
		// Omarchy changes to the other one as the machine is plugged in or unplugged.
		return when(there(m, "battery.charge"), "Remembered separately for battery and wall power.")
	}
	return ""
}

// there is whether the machine is known to have something.
func there(m machine.Machine, name string) bool {
	state := m.State(name)
	return state != metric.Pending && state != metric.Unavailable
}
