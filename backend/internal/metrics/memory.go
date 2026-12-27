package metrics

import (
	"fmt"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Timeseries{Name: "memory.usage", Unit: Percent, Every: polled, Keep: day(), Read: One(func(h *Host) (float64, error) {
		used, total, err := memory(h, "MemTotal", "MemAvailable")
		return 100 * used / max(total, 1), err
	})})
	Register(Timeseries{Name: "memory.used", Unit: Bytes, Every: polled, Keep: LatestOnly(), Read: One(func(h *Host) (float64, error) {
		used, _, err := memory(h, "MemTotal", "MemAvailable")
		return used, err
	})})
	Register(Timeseries{Name: "memory.free", Unit: Bytes, Every: polled, Keep: LatestOnly(), Read: One(func(h *Host) (float64, error) {
		used, total, err := memory(h, "MemTotal", "MemAvailable")
		return total - used, err
	})})
	Register(Timeseries{Name: "memory.swap_used", Unit: Bytes, Every: polled, Keep: LatestOnly(), Read: One(func(h *Host) (float64, error) {
		used, total, err := memory(h, "SwapTotal", "SwapFree")
		if err == nil && total == 0 {
			err = Lacks("swap")
		}
		return used, err
	})})
	Register(Fact{Name: "memory.swap_total", Read: func(h *Host) (string, error) {
		_, total, err := memory(h, "SwapTotal", "SwapFree")
		if err == nil && total == 0 {
			err = Lacks("swap")
		}
		return size(total), err
	}})
	Register(Fact{Name: "memory.total", Read: func(h *Host) (string, error) {
		_, total, err := memory(h, "MemTotal", "MemAvailable")
		return size(total), err
	}})
}

// memory reads two lines of /proc/meminfo and returns how much of the first is not in the second.
func memory(h *Host, all, free string) (used, total float64, err error) {
	text, err := h.File("/proc/meminfo")
	if err != nil {
		return 0, 0, err
	}
	found := map[string]float64{}
	for l := range strings.Lines(string(text)) {
		name, value, _ := strings.Cut(l, ":")
		if name == all || name == free {
			kilobytes, err := strconv.ParseFloat(strings.TrimSuffix(strings.TrimSpace(value), " kB"), 64)
			if err != nil {
				return 0, 0, fmt.Errorf("/proc/meminfo: %w", err)
			}
			found[name] = kilobytes * 1024
		}
	}
	if len(found) != 2 {
		return 0, 0, fmt.Errorf("/proc/meminfo has no %s and %s", all, free)
	}
	return found[all] - found[free], found[all], nil
}
