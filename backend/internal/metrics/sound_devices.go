package metrics

import (
	"errors"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(audioDevice("audio.output", speaker, "sinks", "sink", "omarchy-audio-output-set-default"))
	Register(audioDevice("audio.input", microphone, "sources", "source", "omarchy-audio-input-set-default"))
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
			if err != nil {
				return err
			}
			for _, n := range all {
				if n.Name == name {
					return h.Run(set, strconv.Itoa(n.Index), name)
				}
			}
			return errors.New("this device is no longer there")
		},
	}
}
