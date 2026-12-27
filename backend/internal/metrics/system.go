package metrics

import (
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Timeseries{
		Name: "system.uptime", Unit: Seconds, Every: 10 * time.Second, Keep: LatestOnly(),
		Read: One(func(h *Host) (float64, error) { return firstNumber(h, "/proc/uptime") }),
	})
	Register(Fact{Name: "system.omarchy", Read: func(h *Host) (string, error) { return line(h, "omarchy-version") }})
	Register(Fact{Name: "system.kernel", Read: func(h *Host) (string, error) { return trimmed(h, "/proc/sys/kernel/osrelease") }})
	Register(Fact{Name: "system.channel", Read: channel})
	Register(Text{
		Name: "system.restart_needed", On: Every(time.Minute), Keep: NoHistory,
		Read: restartNeeded, Without: "No",
	})
	Offer(Action{Name: "system.boot_colors", Run: func(h *Host, _ Args) (string, error) {
		return "The boot and login screens now use the colors of your theme.", slowly(h, "omarchy-theme-set-splash")
	}})
}
