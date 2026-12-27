package metrics

import (
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Without a microphone wpctl has no answer and doesn't fail, and without speakers PipeWire plays on something
// that isn't there. All settings of one say the same, so that the window can tell it once.
func TestNoSoundDevices(t *testing.T) {
	root := t.TempDir()
	if err := os.Mkdir(filepath.Join(root, "commands"), 0o755); err != nil {
		t.Fatal(err)
	}
	for command, answer := range map[string]string{
		"wpctl get-volume @DEFAULT_AUDIO_SOURCE@": "\n",
		"wpctl get-volume @DEFAULT_AUDIO_SINK@":   "Volume: 1.00\n",
		"pactl get-default-sink":                  "auto_null\n",
		"pactl get-default-source":                "@DEFAULT_SOURCE@\n",
		"pactl -f json list sinks":                `[{"index": 33, "name": "auto_null", "description": "Dummy Output"}]`,
		"pactl -f json list sources":              `[{"index": 33, "name": "auto_null.monitor", "description": "Monitor of Dummy Output"}]`,
	} {
		if err := os.WriteFile(filepath.Join(root, "commands", command), []byte(answer), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	h := metric.NewHost(root, time.Now())
	for name, want := range map[string]string{
		"audio.volume": "no speakers or headphones", "audio.muted": "no speakers or headphones",
		"audio.microphone_volume": "no microphone", "audio.microphone_muted": "no microphone",
	} {
		if _, err := h.Value(name); err == nil || err.Error() != want {
			t.Errorf("%s: %v, not %s", name, err, want)
		}
	}
	for device, choice := range map[string]metric.Choice{
		speaker: audioDevice("a", speaker, "sinks", "sink", "x"), microphone: audioDevice("b", microphone, "sources", "source", "x"),
	} {
		if options, err := choice.Find(h); err != noSound[device] {
			t.Errorf("%s: %v, %v", device, options, err)
		}
	}
}

func TestAudioOptions(t *testing.T) {
	node := func(about, sent, nick, card string) audioNode {
		return audioNode{Name: about, Description: about, Properties: map[string]string{
			"device.profile.description": sent, "node.nick": nick, "device.nick": card,
		}}
	}
	var got []string
	for _, o := range audioOptions([]audioNode{
		node("Navi 21/23 HDMI/DP Audio Controller Digital Stereo (HDMI 5) [PA32QCV]", "Digital Stereo (HDMI 5)", "PA32QCV", "HDA ATI HDMI"),
		node("Navi 21/23 HDMI/DP Audio Controller Digital Stereo (HDMI 2)", "Digital Stereo (HDMI 2)", "HDA ATI HDMI", "HDA ATI HDMI"),
		node("Seiren V3 Analog Stereo", "Analog Stereo", "Seiren V3", "Seiren V3"),
		node("Card Analog Stereo", "Analog Stereo", "Card", "Card"),
		node("Card Digital Stereo (IEC958)", "Digital Stereo (IEC958)", "Card", "Card"),
		{Description: "Headset"},
	}) {
		got = append(got, o.Label)
	}
	want := []string{
		"PA32QCV (display)", "Navi 21/23 HDMI/DP Audio Controller", "Seiren V3",
		"Card Analog Stereo", "Card Digital Stereo (IEC958)", "Headset",
	}
	if !slices.Equal(got, want) {
		t.Errorf("%q", got)
	}
}

func TestAudible(t *testing.T) {
	silent := strings.Repeat("\x02\x00\xfe\xff", saidLong/4)
	at := func(i int) string { return silent[:i] + "\x00\xf0" + silent[i+2:] }
	for name, c := range map[string]struct {
		sound string
		ok    bool
	}{
		"silence": {silent, false}, "a voice": {at(saidLong / 2), true}, "a crackle at the start": {at(100), false}, "no recording": {"", false},
	} {
		if err := audible(c.sound); (err == nil) != c.ok {
			t.Errorf("%s: %v", name, err)
		}
	}
}
