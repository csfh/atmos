package metrics

import (
	"cmp"
	"fmt"
	"regexp"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Fact{Name: "hardware.processor", Read: processor})
	Register(Fact{Name: "hardware.threads", Read: func(h *Host) (string, error) {
		cores, threads, err := processorParts(h)
		if cores == 0 {
			return fmt.Sprintf("%d threads", threads), err
		}
		return fmt.Sprintf("%d cores, %d threads", cores, threads), err
	}})
	// What system.load is measured by.
	Register(Timeseries{Name: "cpu.threads", Unit: Count, Every: time.Hour, Keep: LatestOnly(), Read: One(func(h *Host) (float64, error) {
		_, threads, err := processorParts(h)
		return float64(threads), err
	})})
	Register(Timeseries{Name: "cpu.frequency", Unit: Hertz, Every: polled, Keep: LatestOnly(), Read: One(cpuFrequency)})
}

// processorParts is how many cores all processors have together, or 0 where they don't say, and how many threads.
func processorParts(h *Host) (cores, threads int, err error) {
	out, err := h.File("/proc/cpuinfo")
	all, socket := map[string]bool{}, ""
	for l := range strings.Lines(string(out)) {
		name, value, _ := strings.Cut(l, ":")
		switch strings.TrimSpace(name) {
		case "processor":
			threads++
		case "physical id":
			socket = value
		case "core id":
			all[socket+value] = true
		}
	}
	return len(all), threads, err
}

func processor(h *Host) (string, error) {
	text, err := h.File("/proc/cpuinfo")
	if err != nil {
		return "", err
	}
	for l := range strings.Lines(string(text)) {
		if name, value, _ := strings.Cut(l, ":"); strings.TrimSpace(name) == "model name" {
			return processorName(value), nil
		}
	}
	return "", Absent("the processor doesn't report its name")
}

// processorName is what a processor is called, without what else its maker writes there.
func processorName(told string) string {
	name := strings.Join(strings.Fields(processorMarks.ReplaceAllString(told, "")), " ")
	return cmp.Or(processorRest.ReplaceAllString(name, ""), name)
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

var (
	processorMarks = regexp.MustCompile(`(?i)\((r|tm|c)\)`)
	// The graphics, the speed and the number of cores are told by themselves.
	processorRest = regexp.MustCompile(`(?i)\s+((w/|with radeon|@|cpu @|(\d+|dual|quad|six|eight|twelve|sixteen)-core\b).*|processor)$`)
)
