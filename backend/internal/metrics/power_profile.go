package metrics

import . "github.com/csfh/atmos/backend/internal/metric"

func init() {
	Register(Choice{
		Name:    "power.profile",
		Options: []string{"power-saver", "balanced", "performance"},
		On:      powerProfiles,
		Read:    powerProfile,
		Write:   func(h *Host, profile string) error { return h.Run("omarchy-powerprofiles-set", "autodetect", profile) },
		Keep:    500,
	})
}

const powerProfiles = Service("org.freedesktop.UPower.PowerProfiles")

func powerProfile(h *Host) (string, error) {
	return Property[string](h, powerProfiles, "/org/freedesktop/UPower/PowerProfiles",
		"org.freedesktop.UPower.PowerProfiles.ActiveProfile")
}
