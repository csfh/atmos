package metrics

import (
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	// Asking a screen over its cable takes a moment, so not often.
	Register(Level{
		Name: "displays.brightness", Unit: Percent, Min: 1, Max: 100, On: Every(15 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			said, err := line(h, "omarchy-brightness-display")
			if err != nil {
				return 0, err
			}
			v, err := strconv.ParseFloat(strings.TrimSuffix(said, "%"), 64)
			if err != nil {
				return 0, Absent("the screen doesn't report its brightness")
			}
			return v, nil
		},
		Write: func(h *Host, v float64) error {
			return h.Run("omarchy-brightness-display", "--no-osd", decimal(v)+"%")
		},
	})
}
