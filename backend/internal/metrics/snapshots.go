package metrics

import (
	"errors"
	"regexp"
	"strconv"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Offer(Action{Name: "system.snapshot", Run: func(h *Host, _ Args) (string, error) {
		return "Continue in the terminal window that opens.", inTerminal(h, "omarchy-snapshot create")
	}})
	// With either boot loader it lists the snapshots, asks before it restores one, and keeps the system as it is.
	Offer(Action{Name: "system.restore_snapshot", Run: func(h *Host, _ Args) (string, error) {
		return "Continue in the terminal window that opens.", inTerminal(h, "omarchy-snapshot restore")
	}})
	Register(Level{
		Name: "startup.snapshots", Unit: Count, Min: 1, Max: 30, Step: 1, On: Every(time.Minute), Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			text, err := h.File(snapperOf)
			if err != nil {
				return 0, Lacks("snapshots of the system")
			}
			if m := snapshotLimit.FindStringSubmatch(string(text)); m != nil {
				return strconv.ParseFloat(m[1], 64)
			}
			return 0, errors.New("snapper doesn't say how many it keeps")
		},
		Write: func(h *Host, many float64) error {
			n := decimal(many)
			return h.Admin("snapper", "-c", "root", "set-config", "NUMBER_LIMIT="+n, "NUMBER_LIMIT_IMPORTANT="+n)
		},
	})
}

var snapshotLimit = regexp.MustCompile(`(?m)^NUMBER_LIMIT="?(\d+)"?\s*$`)

const snapperOf = "/etc/snapper/configs/root"
