package metrics

import (
	"fmt"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// day keeps a day in fine steps and a month in coarse ones.
func day() Keep {
	return Record(10*time.Second, 24*time.Hour).ThenAverage(5*time.Minute, 30*24*time.Hour)
}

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
	Register(Timeseries{Name: "system.load", Unit: Factor, Every: 5 * time.Second, Keep: day(), Read: One(func(h *Host) (float64, error) {
		return firstNumber(h, "/proc/loadavg")
	})})
	Register(Timeseries{Name: "cpu.frequency", Unit: Hertz, Every: polled, Keep: LatestOnly(), Read: One(cpuFrequency)})
	Register(Timeseries{Name: "disk.read", Unit: BytesPerSecond, Every: polled, Keep: day(), Read: Rate(diskTraffic(5))})
	Register(Timeseries{Name: "disk.written", Unit: BytesPerSecond, Every: polled, Keep: day(), Read: Rate(diskTraffic(9))})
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

func size(bytes float64) string {
	unit := 0
	for bytes >= 1024 && unit < 4 {
		bytes, unit = bytes/1024, unit+1
	}
	return strconv.FormatFloat(round(bytes, 1), 'f', -1, 64) + " " + [...]string{"B", "KB", "MB", "GB", "TB"}[unit]
}

// cpuFrequency is the average over the threads.
func cpuFrequency(h *Host) (float64, error) {
	names, err := h.List("/sys/devices/system/cpu/cpufreq")
	total, count := 0.0, 0.0
	for _, name := range names {
		if v, err := firstNumber(h, "/sys/devices/system/cpu/cpufreq/"+name+"/scaling_cur_freq"); err == nil {
			total, count = total+v*1000, count+1
		}
	}
	if err == nil && count == 0 {
		err = Absent("the processor doesn't report its speed")
	}
	return total / max(count, 1), err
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
