package metrics

import (
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Toggle{
		Name: "tweaks.trim", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			state, err := unitProperty(h, "fstrim.timer", "ActiveState")
			return state == "active", err
		},
		Write: func(h *Host, on bool) error {
			return asking(h, "systemctl", either(on, "enable", "disable"), "--now", "fstrim.timer")
		},
	})
}
