package metrics

import (
	"fmt"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Timeseries{Name: "disk.read", Unit: BytesPerSecond, Every: polled, Keep: day(), Read: Rate(diskTraffic(5))})
	Register(Timeseries{Name: "disk.written", Unit: BytesPerSecond, Every: polled, Keep: day(), Read: Rate(diskTraffic(9))})
}

// diskTraffic sums a column of /proc/diskstats, in sectors of 512 bytes, over whole real disks.
func diskTraffic(column int) func(*Host) (map[string]float64, error) {
	return func(h *Host) (map[string]float64, error) {
		text, err := h.File("/proc/diskstats")
		if err != nil {
			return nil, err
		}
		total := 0.0
		for l := range strings.Lines(string(text)) {
			f := strings.Fields(l)
			// A partition has no entry of its own here, and a virtual disk no device.
			if len(f) <= column || !h.Exists("/sys/block/"+f[2]+"/device") {
				continue
			}
			v, err := strconv.ParseFloat(f[column], 64)
			if err != nil {
				return nil, fmt.Errorf("/proc/diskstats: %w", err)
			}
			total += v * 512
		}
		return map[string]float64{"": total}, nil
	}
}
