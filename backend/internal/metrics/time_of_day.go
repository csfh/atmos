package metrics

import (
	"strconv"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Toggle{
		Name: "system.network_time", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			v, err := shown(h, "NTP", "timedatectl", "show")
			return v == "yes", err
		},
		Write: func(h *Host, on bool) error { return asking(h, "timedatectl", "set-ntp", strconv.FormatBool(on)) },
	})
	Register(Text{
		Name: "system.clock", On: Every(5 * time.Second), Keep: NoHistory, Without: "Not synchronized",
		Read: func(h *Host) (string, error) {
			if on, err := shown(h, "NTP", "timedatectl", "show"); err != nil {
				return "", err
			} else if on != "yes" {
				return "Set manually", nil
			}
			right, err := shown(h, "NTPSynchronized", "timedatectl", "show")
			return either(right == "yes", "Synchronized", ""), err
		},
	})
	// It asks for the time as it starts, where it would else wait for longer after each time that it got no answer.
	Offer(Action{Name: "system.synchronize_clock", Run: func(h *Host, _ Args) (string, error) {
		return "", asking(h, "systemctl", "restart", "systemd-timesyncd.service")
	}})
}
