package metrics

import (
	"errors"
	"fmt"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Offer(Action{Name: "disks.speed_test", Run: func(h *Host, _ Args) (string, error) {
		// Eight seconds of each, and what it takes to write the files first, which on a slow drive is a while.
		out, err := h.Do(Do{Name: "omarchy-disk-speedtest", Within: 3 * time.Minute})
		if err != nil {
			return "", err
		}
		return driveSpeed(out)
	}})
}

// driveSpeed is what the speed test found, in megabytes a second. It prints a line for each second, and the
// average of all at the end of each part.
func driveSpeed(out string) (string, error) {
	last := map[string]float64{}
	for l := range strings.Lines(out) {
		what, rate, _ := strings.Cut(strings.TrimSpace(l), " ")
		if v, err := strconv.ParseFloat(rate, 64); err == nil {
			last[what] = v
		}
	}
	read, write := last["read"], last["write"]
	if read == 0 || write == 0 {
		return "", errors.New("the speed test returned no result")
	}
	return fmt.Sprintf("Reads %.0f MB/s, writes %.0f MB/s", read, write), nil
}
