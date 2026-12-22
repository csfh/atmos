package metrics

import (
	"fmt"
	"math"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// PipeWire has no D-Bus service, so these are read with wpctl on a beat. They keep no history:
// that would run wpctl every two seconds all day.
func init() {
	Register(Level{
		Name: "audio.volume",
		Unit: Percent,
		Max:  100,
		On:   Every(2 * time.Second),
		Read: func(h *Host) (float64, error) { v, _, err := volume(h, "@DEFAULT_AUDIO_SINK@"); return v, err },
		Keep: NoHistory,
	})
	Register(Toggle{
		Name: "audio.muted",
		On:   Every(2 * time.Second),
		Read: func(h *Host) (bool, error) { _, muted, err := volume(h, "@DEFAULT_AUDIO_SINK@"); return muted, err },
		Keep: NoHistory,
	})
	Register(Toggle{
		Name: "audio.microphone_muted",
		On:   Every(2 * time.Second),
		Read: func(h *Host) (bool, error) { _, muted, err := volume(h, "@DEFAULT_AUDIO_SOURCE@"); return muted, err },
		Keep: NoHistory,
	})
}

// volume parses `Volume: 0.65 [MUTED]`. It can be above 100 percent.
func volume(h *Host, device string) (percent float64, muted bool, err error) {
	out, err := h.Command("wpctl", "get-volume", device)
	if err != nil {
		return 0, false, err
	}
	fields := strings.Fields(out)
	if len(fields) < 2 || fields[0] != "Volume:" {
		return 0, false, fmt.Errorf("wpctl said %q", strings.TrimSpace(out))
	}
	v, err := strconv.ParseFloat(fields[1], 64)
	if err != nil {
		return 0, false, fmt.Errorf("wpctl said %q", strings.TrimSpace(out))
	}
	return math.Round(v * 100), strings.Contains(out, "[MUTED]"), nil
}
