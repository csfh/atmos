package metrics

import (
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Timeseries{Name: "system.load", Unit: Factor, Every: 5 * time.Second, Keep: day(), Read: One(func(h *Host) (float64, error) {
		return firstNumber(h, "/proc/loadavg")
	})})
}
