package metrics

import . "github.com/csfh/atmos/backend/internal/metric"

func init() {
	Register(Fact{Name: "power.firmware_settings", Read: firmwareSettings})
	for name, run := range map[string][]string{
		"power.lock": {"omarchy-system-lock"}, "power.suspend": {"systemctl", "suspend"},
		// These close the apps first, in a unit of their own, and tell by themselves if they fail.
		"power.log_out": {"omarchy-system", "logout"}, "power.restart": {"omarchy-system", "reboot"},
		"power.shut_down": {"omarchy-system", "shutdown"}, "power.firmware": {"omarchy-system", "firmware"},
		"power.hibernate": {"systemctl", "hibernate"},
	} {
		Offer(Action{Name: name, Run: func(h *Host, _ Args) (string, error) { return "", h.Run(run[0], run[1:]...) }})
	}
}

func firmwareSettings(h *Host) (string, error) {
	if !h.Exists("/sys/firmware/efi") {
		return "", Lacks("UEFI firmware")
	}
	return available, nil
}
