package metrics

import (
	"regexp"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// hyprsunset, which tints the screen, does so by the clock on its own, if its file says when and it runs from
// login on. Omarchy tells people to write these lines by hand.
const (
	sunsetFile = ".config/hypr/hyprsunset.conf"
	sunsetUnit = "hyprsunset.service"
	sunsetOn   = ".config/systemd/user/graphical-session.target.wants/" + sunsetUnit
	noSchedule = "never"
	// morning is when it ends unless the file says so. Omarchy's does, and says the same.
	morning = "07:00"
)

var (
	ourSunset = regexp.MustCompile(`(?ms)^# atmos:night-light\n.*?^# atmos:night-light end\n`)
	sunsets   = regexp.MustCompile(`(?ms)^[ \t]*profile[ \t]*\{(.*?)\}`)
	sunsetKey = regexp.MustCompile(`(?m)^[ \t]*(\w+)[ \t]*=[ \t]*([^#\n]*?)[ \t]*(?:#.*)?$`)
)

func init() {
	Register(Toggle{
		Name: "displays.night_light", On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			light, err := nightLight(h)
			return light.Enabled, err
		},
		Write: func(h *Host, _ bool) error { return h.Run("omarchy-toggle-nightlight") }, // only called when it differs
	})
	Register(Level{
		Name: "displays.night_light_temperature", Unit: Kelvin, Min: 2500, Max: 5900, Step: 100, On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			switch light, err := nightLight(h); {
			case err != nil:
				return 0, err
			case !light.Enabled || light.Temperature == nil:
				return 0, Absent("night light is off")
			default:
				return *light.Temperature, nil
			}
		},
		Write: func(h *Host, v float64) error {
			if err := h.Run("hyprctl", "hyprsunset", "temperature", decimal(v)); err != nil {
				return err
			}
			return scheduleWarmth(h, v)
		},
	})
}

type nightLightState struct {
	Enabled     bool
	Temperature *float64
}

// nightLight asks Omarchy, unless nothing runs that could tint the screen. That is so on most machines for
// most of the day, and asking takes two programs each time.
func nightLight(h *Host) (light nightLightState, err error) {
	listening, err := h.Text("/proc/net/unix")
	if err == nil && listening != "" && !strings.Contains(listening, "/.hyprsunset.sock") {
		return light, nil
	}
	return light, askJSON(h, &light, "omarchy-toggle-nightlight", "--status")
}
