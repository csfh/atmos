package metrics

import (
	"fmt"
	"path"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Timeseries{
		Name: "network.received", Unit: BytesPerSecond, Every: polled, Read: Rate(traffic(0)),
		Keep: day(),
	})
	Register(Timeseries{
		Name: "network.sent", Unit: BytesPerSecond, Every: polled, Read: Rate(traffic(8)),
		Keep: day(),
	})
}

// traffic reads a column of /proc/net/dev for real network adapters. What goes through a VPN or a
// bridge also goes through one of them, and would count twice.
func traffic(column int) func(*Host) (map[string]float64, error) {
	return func(h *Host) (map[string]float64, error) {
		text, err := h.File("/proc/net/dev")
		if err != nil {
			return nil, err
		}
		total := 0.0
		for l := range strings.Lines(string(text)) {
			name, numbers, ok := strings.Cut(l, ":")
			name = strings.TrimSpace(name)
			fields := strings.Fields(numbers)
			if !ok || len(fields) <= column || !h.Exists(path.Join("/sys/class/net", name, "device")) {
				continue
			}
			v, err := strconv.ParseFloat(fields[column], 64)
			if err != nil {
				return nil, fmt.Errorf("/proc/net/dev: %w", err)
			}
			total += v
		}
		return map[string]float64{"": total}, nil
	}
}
