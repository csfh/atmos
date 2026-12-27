package metrics

import (
	"fmt"
	"slices"
	"strconv"
	"sync"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	controls{table: "displays.controls", action: "displays.set_control", every: 30 * time.Second, within: 15 * time.Second, read: displayControls}.offer()
}

// knob is what a display has in its own menu, by the code of it in the standard for that, VESA's MCCS.
type knob struct {
	code, name, label, about string
	// names are what its values stand for. Without them it is a number, up to what the display says.
	names map[string]string
	// other is what a value that has no name is called.
	other  string
	trial  bool
	silent bool
}

// options are what a display offers of a knob, and what is chosen now.
func (k knob) options(values []string, now string) []Option {
	var all []Option
	for _, value := range values {
		if name := k.names[value]; name != "" {
			all = append(all, Option{Value: value, Label: name})
		} else if k.name == "input" { // one that the standard doesn't name is there all the same
			all = append(all, Option{Value: value, Label: k.other + " " + value})
		}
	}
	return withOption(all, now, k.other+" "+now)
}

var knobs = []knob{
	{code: "12", name: "contrast", label: "Contrast"},
	{code: "14", name: "preset", label: "Color preset", about: "A lower temperature is warmer.", other: "Preset", names: map[string]string{
		"01": "sRGB", "02": "Native", "03": "4000 K", "04": "5000 K", "05": "6500 K", "06": "7500 K", "07": "8200 K", "08": "9300 K",
		"09": "10,000 K", "0a": "11,500 K", "0b": "User 1", "0c": "User 2", "0d": "User 3",
	}},
	{code: "87", name: "sharpness", label: "Sharpness"},
	{code: "62", name: "speaker_volume", label: "Speaker volume"},
	{code: "60", name: "input", label: "Input", about: "If it stays dark, switch back with the display's buttons.",
		other: "Input", trial: true, silent: true, names: map[string]string{
			"01": "VGA 1", "02": "VGA 2", "03": "DVI 1", "04": "DVI 2", "0f": "DisplayPort 1", "10": "DisplayPort 2", "11": "HDMI 1", "12": "HDMI 2",
		}},
}

func displayControls(h *Host) ([]control, error) {
	if !h.Has("ddcutil") {
		return nil, Absent("ddcutil is not installed")
	}
	all, err := monitors(h)
	if err != nil {
		return nil, err
	}
	all = slices.DeleteFunc(all, func(m monitor) bool { return m.Disabled })
	found := make([][]control, len(all))
	var asked sync.WaitGroup
	for i, m := range all {
		asked.Go(func() { found[i] = knobsOf(h, m) })
	}
	asked.Wait()
	out := slices.Concat(found...)
	if len(out) == 0 {
		return nil, Lacks("display that takes settings from the machine")
	}
	return out, nil
}

func knobsOf(h *Host, m monitor) []control {
	bus, folder := busOf(h, m.Name)
	if bus == "" {
		return nil
	}
	// It takes a second or more, and is the same for as long as this display is plugged in there.
	said, err := h.CommandWhile(h.SignOf(folder+"/edid")+m.Description, "ddcutil", "--bus", bus, "--brief", "capabilities")
	if err != nil {
		return nil
	}
	has := offered(said)
	args := []string{"--bus", bus, "--brief", "getvcp"}
	for _, k := range knobs {
		if _, ok := has[k.code]; ok {
			args = append(args, k.code)
		}
	}
	if len(args) == 4 {
		return nil
	}
	said, err = h.Slow(10*time.Second, "ddcutil", args...)
	if err != nil {
		return nil
	}
	now := answers(said)
	title := displayName(h, m.Name)
	var out []control
	for _, k := range knobs {
		v, ok := now[k.code]
		if !ok {
			continue
		}
		c := control{device: m.Name, title: title, name: k.name, label: k.label, about: k.about, trial: k.trial, silent: k.silent}
		if k.names == nil {
			c.now, c.high, c.step = strconv.Itoa(v.now), float64(v.most), 1
		} else {
			c.now = fmt.Sprintf("%02x", v.now&0xff)
			c.options = k.options(has[k.code], c.now)
		}
		if c.high <= 0 && len(c.options) < 2 {
			continue // there is nothing to set
		}
		c.write = func(h *Host, to string) error {
			if k.names != nil {
				to = "0x" + to
			}
			// Without a look at whether it took it, which is done here, and of an input can't be.
			_, err := h.Do(Do{Name: "ddcutil", Args: []string{"--bus", bus, "--noverify", "setvcp", k.code, to}, Within: 15 * time.Second})
			return err
		}
		out = append(out, c)
	}
	return out
}
