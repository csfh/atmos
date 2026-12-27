package metrics

import (
	"fmt"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Toggle{
		Name: "notifications.do_not_disturb", Keep: NoHistory,
		// The shell writes it down for its next start. What it says itself is right without that, too.
		On: Files(polled, omarchyState+"notifications/quiet.json"),
		Read: func(h *Host) (bool, error) {
			said, err := line(h, "omarchy-shell", "notifications", "isDnd")
			if err == nil && said != "on" && said != "off" {
				err = fmt.Errorf("the Omarchy shell gave an unexpected answer: %q", said)
			}
			return said == "on", err
		},
		Write: func(h *Host, on bool) error { return h.Run("omarchy-shell", "notifications", "setDnd", onOff(on)) },
	})
	Offer(Action{Name: "notifications.test", Run: func(h *Host, _ Args) (string, error) {
		return "", h.Run("omarchy-notification-send", "Atmos", "This is what a notification looks like.")
	}})
	Offer(Action{Name: "notifications.clear", Run: func(h *Host, _ Args) (string, error) {
		return "", h.Run("omarchy-shell", "notifications", "dismissAll")
	}})
	// The last six of a day. Without any it shows a notification that says so.
	Offer(Action{Name: "notifications.show_recent", Run: func(h *Host, _ Args) (string, error) {
		return "", h.Run("omarchy-shell", "notifications", "showHistory")
	}})
}
