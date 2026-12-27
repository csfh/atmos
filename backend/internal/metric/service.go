package metric

import (
	"errors"
	"os"
	"path/filepath"
	"slices"
)

// services are what people know those of the system as, whose names on the bus are addresses, and their units.
var services = map[Service]struct{ called, unit string }{
	"org.bluez":                            {"the Bluetooth service", "bluetooth.service"},
	"org.freedesktop.NetworkManager":       {"NetworkManager", "NetworkManager.service"},
	"org.freedesktop.UDisks2":              {"the disk service", "udisks2.service"},
	"org.freedesktop.UPower":               {"the battery service", "upower.service"},
	"org.freedesktop.UPower.PowerProfiles": {"the power profile service", "power-profiles-daemon.service"},
}

// unitFolders are where the units of the system are.
var unitFolders = []string{"/etc/systemd/system", "/usr/lib/systemd/system"}

func (s Service) called() string {
	if known, ok := services[s]; ok {
		return known.called
	}
	return string(s)
}

// gone is why nobody answers for a service.
func (s Service) gone() error {
	known, ok := services[s]
	there := func(folder string) bool {
		_, err := os.Stat(filepath.Join(folder, known.unit))
		return err == nil
	}
	if ok && !slices.ContainsFunc(unitFolders, there) {
		return Mendable(known.called, known.called+" is not installed", nil)
	}
	return s.stopped()
}

// stopped is that a service isn't running, and what starts it, if its unit is known.
func (s Service) stopped() error {
	why := s.called() + " is not running"
	if known, ok := services[s]; ok {
		return Mendable(known.called, why, Back("services.start", Args{"name": known.unit, "user": false}))
	}
	return Absent(why)
}

func (s Service) silent() error { return errors.New(s.called() + " did not answer") }
