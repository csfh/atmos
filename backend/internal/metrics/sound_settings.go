package metrics

import (
	"cmp"
	"fmt"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	controls{table: "audio.cards", action: "audio.set_card", every: 5 * time.Second, read: soundCards}.offer()
	Register(Choice{
		Name: "audio.sample_rates", On: Every(5 * time.Second), Keep: NoHistory, Others: true,
		Find: func(h *Host) ([]Option, error) {
			all := options("48000", "Always 48 kHz", "44100 48000", "44.1 or 48 kHz", allRates, "Up to 192 kHz")
			now, err := pipewire(h, "clock.allowed-rates")
			return withOption(all, now, now+" Hz"), err
		},
		Read:  func(h *Host) (string, error) { return pipewire(h, "clock.allowed-rates") },
		Write: func(h *Host, to string) error { return setPipewire(h, "clock.allowed-rates", "[ "+to+" ]") },
	})
	Register(Choice{
		Name: "audio.buffer", On: Every(5 * time.Second), Keep: NoHistory, Others: true,
		Find: func(h *Host) ([]Option, error) {
			var all []Option
			for _, size := range []string{"128", "256", "512", "1024", "2048"} {
				all = append(all, Option{Value: size, Label: bufferName(size)})
			}
			now, err := pipewire(h, "clock.quantum")
			return withOption(all, now, bufferName(now)), err
		},
		Read:  func(h *Host) (string, error) { return pipewire(h, "clock.quantum") },
		Write: func(h *Host, to string) error { return setPipewire(h, "clock.quantum", to) },
	})
	for name, key := range map[string]string{
		"audio.mono":                       "node.features.audio.mono",
		"audio.mute_when_unplugged":        "device.routes.mute-on-alsa-playback-removed",
		"audio.mute_when_bluetooth_leaves": "device.routes.mute-on-bluetooth-playback-removed",
		"audio.headset_microphone":         "bluetooth.autoswitch-to-headset-profile",
	} {
		Register(Toggle{
			Name: name, On: Every(5 * time.Second), Keep: NoHistory,
			Read: func(h *Host) (bool, error) {
				if !h.Has("wpctl") {
					return false, Absent("WirePlumber is not installed")
				}
				out, err := h.Command("wpctl", "settings", key)
				if err != nil {
					return false, err
				}
				_, now, ok := strings.Cut(out, "Value: ")
				if !ok {
					return false, Absent("this WirePlumber doesn't have it")
				}
				return strings.HasPrefix(now, "true"), nil
			},
			// Saved, it is there again after a restart.
			Write: func(h *Host, on bool) error { return h.Run("wpctl", "settings", "--save", key, strconv.FormatBool(on)) },
		})
	}
}

const allRates = "44100 48000 88200 96000 176400 192000"

func bufferName(size string) string {
	v, _ := strconv.ParseFloat(size, 64)
	return fmt.Sprintf("%s samples (%s ms)", size, luaValue(round(v/48, 1)))
}

var metadataLine = regexp.MustCompile(`key:'([^']+)' value:'([^']*)'`)

// pipewire is one of its settings, as it runs.
func pipewire(h *Host, key string) (string, error) {
	if !h.Has("pw-metadata") {
		return "", Absent("PipeWire is not installed")
	}
	out, err := h.Command("pw-metadata", "-n", "settings")
	if err != nil {
		return "", err
	}
	for _, m := range metadataLine.FindAllStringSubmatch(out, -1) {
		if m[1] == key {
			return strings.Join(strings.Fields(strings.Trim(strings.ReplaceAll(m[2], ",", " "), "[] ")), " "), nil
		}
	}
	return "", fmt.Errorf("PipeWire doesn't report %s", key)
}

const pipewireFile = ".config/pipewire/pipewire.conf.d/atmos.conf"

var pipewireValue = regexp.MustCompile(`^(\d+|\[ \d+( \d+)* \])$`)

var pipewireLine = regexp.MustCompile(`^\s*default\.(clock\.[a-z-]+) = (.+?)\s*$`)

// setPipewire changes it now, and writes it down for the next start.
func setPipewire(h *Host, key, to string) error {
	if !pipewireValue.MatchString(to) {
		return fmt.Errorf("%q can't be set", to)
	}
	if err := h.Run("pw-metadata", "-n", "settings", "0", key, to); err != nil {
		return err
	}
	return h.Edit(h.Home(pipewireFile), func(text string) (string, error) {
		lines := []string{"# Written by Atmos. `atmos reset` removes it.", "context.properties = {"}
		for l := range strings.Lines(text) {
			if m := pipewireLine.FindStringSubmatch(l); m != nil && m[1] != key {
				lines = append(lines, "    default."+m[1]+" = "+m[2])
			}
		}
		lines = append(lines, "    default."+key+" = "+to, "}")
		return strings.Join(lines, "\n") + "\n", nil
	})
}

// soundCards are the ways that each card can be used, which its outputs and inputs come from.
func soundCards(h *Host) ([]control, error) {
	var all []struct {
		Name          string
		ActiveProfile string `json:"active_profile"`
		Properties    map[string]any
		Profiles      map[string]struct {
			Description string
			Priority    float64
			Available   bool
		}
	}
	if err := askJSON(h, &all, "pactl", "-f", "json", "list", "cards"); err != nil {
		return nil, err
	}
	var out []control
	for _, card := range all {
		title, _ := card.Properties["device.description"].(string)
		c := control{device: card.Name, title: cmp.Or(title, card.Name), name: "profile", label: "Used for", now: card.ActiveProfile}
		type ranked struct {
			Option
			priority float64
		}
		var ways []ranked
		for value, p := range card.Profiles {
			if p.Available || value == card.ActiveProfile {
				ways = append(ways, ranked{Option{Value: value, Label: p.Description}, p.Priority})
			}
		}
		slices.SortFunc(ways, func(a, b ranked) int {
			return cmp.Or(cmp.Compare(b.priority, a.priority), cmp.Compare(a.Value, b.Value))
		})
		for _, way := range ways {
			c.options = append(c.options, way.Option)
		}
		if len(c.options) < 2 {
			continue
		}
		c.write = func(h *Host, to string) error { return h.Run("pactl", "set-card-profile", card.Name, to) }
		out = append(out, c)
	}
	slices.SortStableFunc(out, func(a, b control) int { return cmp.Compare(a.title, b.title) })
	if len(out) == 0 {
		return nil, Absent("no sound card")
	}
	return out, nil
}
