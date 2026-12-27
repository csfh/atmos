package metrics

import (
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Toggle{
		Name: "tweaks.crash_reports", On: Every(5 * time.Second), Keep: NoHistory,
		Read:  func(h *Host) (bool, error) { return !h.Exists(h.Home(omarchyState + "toggles/crash-capture-off")), nil },
		Write: flipped("omarchy-toggle-crash-capture", "toggles/crash-capture-off"),
	})
}
