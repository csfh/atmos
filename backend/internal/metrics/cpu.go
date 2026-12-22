// Package metrics declares every metric atmosd reports. To add one, Register it, add its files to
// testdata/before and testdata/after and its result to testdata/expected.json, then run
// `just build`.
package metrics

import (
	"fmt"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Timeseries{
		Name:  "cpu.thread.usage",
		Unit:  Percent,
		Every: time.Second,
		Read:  Share(cpuThreads),
		Keep:  Record(10*time.Second, 24*time.Hour).ThenAverage(5*time.Minute, 30*24*time.Hour),
	})
	Register(Timeseries{
		Name:  "cpu.usage",
		Unit:  Percent,
		Every: time.Second,
		Read:  Share(cpuTotal),
		Keep:  Record(10*time.Second, 24*time.Hour).ThenAverage(5*time.Minute, 30*24*time.Hour),
	})
}

// cpuThreads is busy time out of all time by thread number.
func cpuThreads(h *Host) (map[string]Counter, error) {
	all, err := cpuTimes(h)
	delete(all, "")
	return all, err
}

func cpuTotal(h *Host) (map[string]Counter, error) {
	all, err := cpuTimes(h)
	if err != nil {
		return nil, err
	}
	return map[string]Counter{"": all[""]}, nil
}

// cpuTimes parses the cpu lines of /proc/stat. The key "" is the whole processor.
func cpuTimes(h *Host) (map[string]Counter, error) {
	stat, err := h.File("/proc/stat")
	if err != nil {
		return nil, err
	}
	out := map[string]Counter{}
	for line := range strings.Lines(string(stat)) {
		fields := strings.Fields(line)
		if len(fields) == 0 || !strings.HasPrefix(fields[0], "cpu") {
			continue
		}
		// user nice system idle iowait irq softirq steal; the guest times after them are
		// already part of user and nice.
		if len(fields) < 9 {
			return nil, fmt.Errorf("/proc/stat: %s has %d fields", fields[0], len(fields))
		}
		var total, idle float64
		for i, field := range fields[1:9] {
			v, err := strconv.ParseFloat(field, 64)
			if err != nil {
				return nil, fmt.Errorf("/proc/stat: %s: %w", fields[0], err)
			}
			total += v
			if i == 3 || i == 4 {
				idle += v
			}
		}
		out[strings.TrimPrefix(fields[0], "cpu")] = Counter{Part: total - idle, Total: total}
	}
	if _, ok := out[""]; !ok {
		return nil, fmt.Errorf("/proc/stat: no cpu line")
	}
	return out, nil
}
