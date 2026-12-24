package metrics

import (
	"encoding/binary"
	"encoding/json"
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
var noSound = map[string]error{speaker: Absent("no speakers or headphones"), microphone: Absent("no microphone")}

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
				return h.Run("wpctl", "set-mute", device, map[bool]string{true: "1", false: "0"}[on])
			},
		})
	}
	Register(audioDevice("audio.output", speaker, "sinks", "sink", "omarchy-audio-output-set-default"))
	Register(audioDevice("audio.input", microphone, "sources", "source", "omarchy-audio-input-set-default"))
	Offer(Action{Name: "audio.test", Run: func(h *Host, _ Args) (string, error) {
		return "", play(h, 2, testSound())
	}})
	Offer(Action{Name: "audio.restart", Run: restartAudio})
	Offer(Action{Name: "audio.test_microphone", Run: func(h *Host, _ Args) (string, error) {
		// It is in memory only. What records doesn't end well by itself, so the shell takes as much as
		// is needed.
		said, err := h.Do(Do{
			Name: "sh", Args: []string{"-c", fmt.Sprintf("pw-record --raw --format s16 --rate %d --channels 1 - | head -c %d", testRate, saidLong)},
			Within: 8 * time.Second,
		})
		if err != nil {
			return "", errors.New("no sound came from the microphone")
		}
		if err := audible(said); err != nil && !h.Pretending() {
			return "", err
		}
		return "", play(h, 1, said)
	}})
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

// play plays samples of 16 bits on what is chosen for sound.
func play(h *Host, channels int, sound string) error {
	_, err := h.Do(Do{
		Name: "pw-play", Args: []string{"--raw", "--format", "s16", "--rate", strconv.Itoa(testRate), "--channels", strconv.Itoa(channels), "-"},
		Input: sound,
	})
	return err
}

// audible is whether a recording from the microphone has more in it than the noise of a silent one.
func audible(sound string) error {
	const (
		opening = testRate / 10 * 2 // Many crackle as they are switched on.
		noise   = 100               // of 32767
	)
	if len(sound) < saidLong {
		return errors.New("no sound came from the microphone")
	}
	for i := opening; i+1 < len(sound); i += 2 {
		if v := int(int16(binary.LittleEndian.Uint16([]byte(sound[i : i+2])))); v > noise || v < -noise {
			return nil
		}
	}
	return errors.New("no sound was recorded. Speak louder, or choose another microphone")
}

const (
	testRate = 48000
	saidLong = 3 * 2 * testRate // bytes of three seconds
)

// testSound is a soft tone on the left and then a higher one on the right, as samples of 16 bits.
func testSound() string {
	const (
		wake = testRate / 4      // Wireless speakers miss the first moment.
		long = testRate * 6 / 10 // of each tone
		loud = 0.25
	)
	out := make([]byte, 0, 4*(2*wake+2*long))
	sample := func(left, right float64) {
		out = binary.LittleEndian.AppendUint16(out, uint16(int16(left*math.MaxInt16)))
		out = binary.LittleEndian.AppendUint16(out, uint16(int16(right*math.MaxInt16)))
	}
	tone := func(i int, pitch float64) float64 {
		at := float64(i) / testRate
		// It swells and fades, or it would click.
		return loud * min(1, at/0.01) * math.Pow(1-float64(i)/long, 2) * math.Sin(2*math.Pi*pitch*at)
	}
	for range wake {
		sample(0, 0)
	}
	for i := range long {
		sample(tone(i, 523.25), 0)
	}
	for i := range long {
		sample(0, tone(i, 659.25))
	}
	for range wake {
		sample(0, 0)
	}
	return string(out)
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

type audioNode struct {
	Index       int    `json:"index"`
	Name        string `json:"name"`
	Description string `json:"description"`
	// MonitorOf is set on what records an output, which nobody would pick as a microphone.
	MonitorOf  string            `json:"monitor_source"`
	Properties map[string]string `json:"properties"`
}

// title is what people call it. PipeWire adds how the sound is sent, and names a screen after
// the chip that it is connected to.
func (n audioNode) title() string {
	sent, nick := n.Properties["device.profile.description"], n.Properties["node.nick"]
	if strings.Contains(sent, "HDMI") && nick != "" && nick != n.Properties["device.nick"] {
		return nick + " (display)"
	}
	if title := strings.TrimSuffix(n.Description, " "+sent); sent != "" && title != "" {
		return title
	}
	return n.Description
}

// audioOptions names each device, and those that would have one name with all that is known.
func audioOptions(all []audioNode) []Option {
	count := map[string]int{}
	for _, n := range all {
		count[n.title()]++
	}
	options := make([]Option, len(all))
	for i, n := range all {
		options[i] = Option{Value: n.Name, Label: n.title()}
		if count[n.title()] > 1 {
			options[i].Label = n.Description
		}
	}
	return options
}

func audioDevice(name, device, kind, one, set string) Choice {
	nodes := func(h *Host) ([]audioNode, error) {
		var all, out []audioNode
		if err := askJSON(h, &all, "pactl", "-f", "json", "list", kind); err != nil {
			return nil, err
		}
		for _, n := range all {
			if n.Name != nowhere && !strings.HasSuffix(n.Name, ".monitor") {
				out = append(out, n)
			}
		}
		if len(out) == 0 {
			return nil, noSound[device]
		}
		return out, nil
	}
	return Choice{
		Name: name, On: soundChanges, Keep: NoHistory,
		Find: func(h *Host) ([]Option, error) {
			all, err := nodes(h)
			return audioOptions(all), err
		},
		Read: func(h *Host) (string, error) { return line(h, "pactl", "get-default-"+one) },
		Write: func(h *Host, name string) error {
			all, err := nodes(h)
			for _, n := range all {
				if n.Name == name {
					return h.Run(set, strconv.Itoa(n.Index), name)
				}
			}
			return err
		},
	}
}

// line is what a command prints, without the space around it.
func line(h *Host, name string, args ...string) (string, error) {
	out, err := h.Command(name, args...)
	return strings.TrimSpace(out), err
}

// lineOf is line for a program that only says what is in a file of the user's.
func lineOf(h *Host, file, name string, args ...string) (string, error) {
	out, err := h.CommandOf(h.Home(file), name, args...)
	return strings.TrimSpace(out), err
}

func askJSON(h *Host, into any, name string, args ...string) error {
	out, err := h.Command(name, args...)
	if err != nil {
		return err
	}
	if err := json.Unmarshal([]byte(out), into); err != nil {
		return fmt.Errorf("%s: %w", name, err)
	}
	return nil
}
