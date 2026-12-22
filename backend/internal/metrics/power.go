package metrics

import . "github.com/csfh/atmos/backend/internal/metric"

const powerProfiles = Service("org.freedesktop.UPower.PowerProfiles")

func init() {
	Register(Choice{
		Name:    "power.profile",
		Options: []string{"power-saver", "balanced", "performance"},
		On:      powerProfiles,
		Read:    powerProfile,
		Keep:    500,
	})
}

func powerProfile(h *Host) (string, error) {
	return Property[string](h, powerProfiles, "/org/freedesktop/UPower/PowerProfiles",
		"org.freedesktop.UPower.PowerProfiles.ActiveProfile")
}
