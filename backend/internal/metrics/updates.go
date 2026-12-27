package metrics

import . "github.com/csfh/atmos/backend/internal/metric"

func init() {
	Offer(Action{Name: "system.update", Run: func(h *Host, _ Args) (string, error) {
		return "The update runs in a terminal window.", inTerminal(h, "omarchy-update")
	}})
}
