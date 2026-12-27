package metrics

import (
	"strconv"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Choice{
		Name: "appearance.font", On: fontFile, Keep: NoHistory,
		Find:  func(h *Host) ([]Option, error) { return optionLines(h, "omarchy-font-list") },
		Read:  func(h *Host) (string, error) { return line(h, "omarchy-font-current") },
		Write: func(h *Host, font string) error { return slowly(h, "omarchy-font-set", font) },
	})
	Register(Level{
		Name: "appearance.text_size", Unit: Pixels, Min: 9, Max: 20, On: styleFiles, Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			text, err := h.Text(h.Home(shellStyle))
			if size, ok := tomlValue(text, "font", "base-size"); err == nil && ok {
				return strconv.ParseFloat(size, 64)
			}
			return 12, err // what Omarchy uses without the line
		},
		Write: func(h *Host, size float64) error { return slowly(h, "omarchy-display-text-size", decimal(size)) },
	})
}
