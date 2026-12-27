package metrics

import (
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	for name, key := range map[string]string{"idle.screensaver": "screensaver", "idle.lock": "lock"} {
		Register(Level{ // 0 is never
			Name: name, Unit: Seconds, Max: 3600, Step: 30, On: configFile, Keep: NoHistory,
			Read:  func(h *Host) (float64, error) { return shellNumber(h, "idle", key) },
			Write: func(h *Host, v float64) error { return setShell(h, "idle", key, v) },
		})
	}
	Register(Toggle{
		Name: "idle.stay_awake", On: switchFiles, Keep: NoHistory,
		Read: func(h *Host) (bool, error) { return h.Exists(h.Home(omarchyState + "indicators/stay-awake")), nil },
		Write: func(h *Host, on bool) error {
			return h.Run("omarchy-toggle-idle", either(on, "stay-awake", "allow-idle"))
		},
	})
	Register(Toggle{
		Name: "idle.screensaver_enabled", On: switchFiles, Keep: NoHistory,
		Read:  func(h *Host) (bool, error) { return !h.Exists(h.Home(omarchyState + "toggles/screensaver-off")), nil },
		Write: flipped("omarchy-toggle-screensaver", "toggles/screensaver-off"),
	})
	Register(Toggle{
		Name: "idle.suspend_in_menu", On: switchFiles, Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			if h.Exists(sleepOff) {
				return false, Absent("Omarchy has turned sleep off on this machine")
			}
			return !h.Exists(h.Home(omarchyState + "toggles/suspend-off")), nil
		},
		Write: flipped("omarchy-toggle-suspend", "toggles/suspend-off"),
	})
	// Omarchy's shell shows the screensaver and locks. These two it leaves out.
	Register(Level{ // 0 is never
		Name: "idle.dim", Unit: Seconds, Max: 3600, Step: 30, On: Every(polled), Keep: NoHistory,
		Read:  func(h *Host) (float64, error) { return own(h, "idle.dim", 0.0) },
		Write: func(h *Host, v float64) error { return setOwn(h, "idle.dim", v, 0) },
	})
	Register(Level{ // 0 is never
		Name: "idle.suspend", Unit: Seconds, Max: 7200, Step: 60, On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			if err := canSleep(h); err != nil {
				return 0, err
			}
			return own(h, "idle.suspend", 0.0)
		},
		Write: func(h *Host, v float64) error { return setOwn(h, "idle.suspend", v, 0) },
	})
}

const sleepOff = "/etc/systemd/sleep.conf.d/omarchy-sleep-disabled.conf"

func canSleep(h *Host) error {
	if h.Exists(sleepOff) {
		return Absent("Omarchy has turned sleep off on this machine")
	}
	if states, err := h.Text("/sys/power/state"); err != nil {
		return err
	} else if strings.TrimSpace(states) == "" {
		return Absent("this machine can't sleep")
	}
	return nil
}
