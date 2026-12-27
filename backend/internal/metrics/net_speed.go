package metrics

import (
	"fmt"
	"regexp"
	"strconv"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Offer(Action{Name: "network.speed_test", Run: speedTest})
}

var megabits = regexp.MustCompile(`(\d+(?:\.\d+)?)`)

func speedTest(h *Host, _ Args) (string, error) {
	said := [2]string{}
	for i, way := range []string{"down", "up"} {
		out, err := h.Do(Do{Name: "omarchy-network-speedtest", Args: []string{way}, Within: time.Minute})
		if err != nil {
			return "", err
		}
		// It prints how fast it is as it goes, so the last number is the result.
		all := megabits.FindAllString(out, -1)
		if len(all) == 0 {
			return "", fmt.Errorf("the speed test returned no result")
		}
		v, _ := strconv.ParseFloat(all[len(all)-1], 64)
		said[i] = fmt.Sprintf("%.0f Mbit/s", v)
	}
	return said[0] + " down, " + said[1] + " up", nil
}
