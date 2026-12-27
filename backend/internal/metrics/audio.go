package metrics

import (
	"errors"
	"fmt"
	"math"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const (
	speaker    = "@DEFAULT_AUDIO_SINK@"
	microphone = "@DEFAULT_AUDIO_SOURCE@"
	// nowhere is what PipeWire plays on where there is nothing to play on. It calls it "Dummy Output".
	nowhere = "auto_null"
)

// The settings of each are told together by these: a reason of its own would make a row for each. The window
// looks for them.
var noSound = map[string]error{speaker: Lacks("speakers or headphones"), microphone: Lacks("microphone")}

// soundChanges is when to read what is said about sound. PipeWire has no D-Bus service, but its commands
// tell of changes, such as those that the keys for the volume make. They also tell of each program that
// plays or asks something, which is of no interest here.
var soundChanges = Told(polled, func(line string) bool {
	return strings.Contains(line, " on sink #") || strings.Contains(line, " on source #") || strings.Contains(line, " on server #")
}, "pactl", "subscribe")

// They keep no history: that would run a command every few seconds all day.
func init() {
	for name, device := range map[string]string{"audio.volume": speaker, "audio.microphone_volume": microphone} {
		Register(Level{
			Name: name, Unit: Percent, Max: 100, On: soundChanges, Keep: NoHistory,
			Read: func(h *Host) (float64, error) { v, _, err := volume(h, device); return v, err },
			Write: func(h *Host, v float64) error {
				return h.Run("wpctl", "set-volume", device, fmt.Sprintf("%.0f%%", v))
			},
		})
	}
	for name, device := range map[string]string{"audio.muted": speaker, "audio.microphone_muted": microphone} {
		Register(Toggle{
			Name: name, On: soundChanges, Keep: NoHistory,
			Read: func(h *Host) (bool, error) { _, muted, err := volume(h, device); return muted, err },
			Write: func(h *Host, on bool) error {
				return h.Run("wpctl", "set-mute", device, either(on, "1", "0"))
			},
		})
	}
	Offer(Action{Name: "audio.restart", Run: restartAudio, Unsettles: "audio."})
}

// restartAudio starts the programs that play sound anew. Only for a USB device that is stuck does the command need
// a password, which it can ask for in a terminal alone. Its own words on that are for one, too.
func restartAudio(h *Host, _ Args) (string, error) {
	const restart = "omarchy-restart-audio"
	if !h.Has(restart) {
		return "", Absent("this version of Omarchy can't restart audio")
	}
	if _, err := h.Do(Do{Name: restart, Within: 2 * time.Minute}); err != nil {
		return "", errors.New("sound still doesn't work. Unplug USB speakers and headsets, plug them in again, and try once more")
	}
	return "", nil
}

// volume parses `Volume: 0.65 [MUTED]`. It can be above 100 percent.
func volume(h *Host, device string) (percent float64, muted bool, err error) {
	out, err := h.Command("wpctl", "get-volume", device)
	if err != nil {
		return 0, false, err
	}
	// Without a microphone wpctl says so only beside its answer, and doesn't fail.
	if device == microphone && strings.TrimSpace(out) == "" {
		return 0, false, noSound[device]
	}
	if device == speaker {
		if name, err := line(h, "pactl", "get-default-sink"); err == nil && name == nowhere {
			return 0, false, noSound[device]
		}
	}
	fields := strings.Fields(out)
	if len(fields) < 2 || fields[0] != "Volume:" {
		return 0, false, fmt.Errorf("wpctl gave an unexpected answer: %q", strings.TrimSpace(out))
	}
	v, err := strconv.ParseFloat(fields[1], 64)
	if err != nil {
		return 0, false, fmt.Errorf("wpctl gave an unexpected answer: %q", strings.TrimSpace(out))
	}
	return math.Round(v * 100), strings.Contains(out, "[MUTED]"), nil
}
