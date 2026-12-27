package metrics

import (
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Timeseries{
		Name: "battery.charge", Unit: Percent, Every: 30 * time.Second,
		Read: One(func(h *Host) (float64, error) { return batteryNumber(h, "Percentage") }),
		Keep: Record(time.Minute, 48*time.Hour).ThenAverage(10*time.Minute, 60*24*time.Hour),
	})
	Register(Text{
		Name: "battery.state", On: upower, Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			state, err := batteryNumber(h, "State")
			names := []string{"Unknown", "Charging", "Discharging", "Empty", "Full", "Waiting to charge", "Waiting to discharge"}
			if i := int(state); err == nil && i > 0 && i < len(names) {
				return names[i], nil
			}
			return names[0], err
		},
	})
	Register(Level{
		Name: "battery.time_left", Unit: Seconds, Max: 24 * 3600, On: upower, Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			for _, field := range []string{"TimeToEmpty", "TimeToFull"} {
				if v, err := batteryNumber(h, field); err != nil || v > 0 {
					return v, err
				}
			}
			return 0, Absent("not known yet")
		},
	})
	Register(Toggle{
		Name: "battery.charge_limit", On: Every(30 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			switch state, err := line(h, "omarchy-battery-limit", "status"); {
			case err != nil:
				return false, err
			case state == "unsupported":
				// Then there is no more to say than of its charge.
				if _, err := h.Value("battery.charge"); err != nil && Code(err) == string(Unavailable) {
					return false, err
				}
				return false, Absent("this machine can't limit charging")
			default:
				return state == "on", nil
			}
		},
		Write: func(h *Host, on bool) error { return h.Run("omarchy-battery-limit", onOff(on)) },
	})
}

const (
	upower  = Service("org.freedesktop.UPower")
	battery = "/org/freedesktop/UPower/devices/DisplayDevice"
	device  = "org.freedesktop.UPower.Device."
)

func batteryNumber(h *Host, field string) (float64, error) {
	switch there, err := Property[bool](h, upower, battery, device+"IsPresent"); {
	case err != nil:
		return 0, err
	case !there:
		return 0, Lacks("battery")
	}
	return Property[float64](h, upower, battery, device+field)
}
