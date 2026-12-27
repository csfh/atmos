package metrics

import (
	"fmt"
	"regexp"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Text{Name: "network.link", On: Every(10 * time.Second), Keep: NoHistory, Read: linkSpeed})
}

var linkMode = regexp.MustCompile(`(\d+)base`)

// linkSpeed is that of the cable in use, and what keeps it from being faster.
func linkSpeed(h *Host) (string, error) {
	names, _ := h.List("/sys/class/net")
	for _, name := range names {
		folder := "/sys/class/net/" + name
		if state, _ := trimmed(h, folder+"/operstate"); state != "up" || h.Exists(folder+"/wireless") || !h.Exists(folder+"/device") {
			continue
		}
		speed, err := firstNumber(h, folder+"/speed")
		if err != nil || speed <= 0 {
			continue
		}
		text := wired(speed)
		if !h.Has("ethtool") {
			return text, nil
		}
		said, err := h.Command("ethtool", name)
		if err != nil {
			return text, nil
		}
		most := map[string]float64{}
		part := ""
		for l := range strings.Lines(said) {
			if head, _, ok := strings.Cut(strings.TrimSpace(l), ":"); ok {
				part = head
			}
			for _, m := range linkMode.FindAllStringSubmatch(l, -1) {
				v, _ := strconv.ParseFloat(m[1], 64)
				most[part] = max(most[part], v)
			}
		}
		here, there := most["Supported link modes"], most["Link partner advertised link modes"]
		switch {
		case here <= speed:
		case there > 0 && there <= speed:
			text += fmt.Sprintf(" (up to %s, but not at the other end)", wired(here))
		default:
			text += fmt.Sprintf(" (up to %s, so check the cable)", wired(here))
		}
		return text, nil
	}
	return "", Lacks("network cable")
}

func wired(v float64) string {
	if v >= 1000 {
		return decimal(v/1000) + " Gb/s"
	}
	return decimal(v) + " Mb/s"
}
