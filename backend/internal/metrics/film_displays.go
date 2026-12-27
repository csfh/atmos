package metrics

import (
	"encoding/json"
	"fmt"
	"math"
	"path"
	"slices"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	controls{table: "film.displays", action: "film.set_display", every: polled, read: filmControls}.offer()
}

// shows is how a display shows color, which Hyprland tells beside the rest.
type shows struct {
	monitor
	CurrentFormat, ColorManagementPreset string
	SDRBrightness, SDRSaturation         float64
	HardwareDetails                      struct {
		HDR, BT2020 bool
		VRRCapable  bool
	}
}

func (m shows) controls(h *Host) []control {
	title := displayName(h, m.Name)
	var out []control
	// What Atmos has a rule for, or "default", which takes the rule away.
	add := func(c control, field string, is func(shows, string) bool) {
		c.device, c.title = m.Name, title
		c.write = func(h *Host, to string) error { return m.rule(h, field, to, is) }
		out = append(out, c)
	}
	ruled := func(field string) string {
		if value := displayRule(h, m.Name, field); value != "" {
			return value
		}
		return byDefault
	}
	whatever := func(shows, string) bool { return true }

	color := options(byDefault, inDisplaySettings, "srgb", "sRGB", "dp3", "Display P3", "edid", "From the display")
	if m.HardwareDetails.BT2020 {
		color = append(color, options("wide", "Wide (BT.2020)")...)
	}
	if m.HardwareDetails.HDR {
		color = append(color, options("hdr", "HDR", "hdredid", "HDR, from the display")...)
	}
	now := ruled("cm")
	about := "This display doesn't say that it can show HDR."
	if m.HardwareDetails.HDR {
		about = "HDR is for brighter highlights and more colors."
	}
	if name := presets[m.ColorManagementPreset]; name != "" && now == byDefault {
		about = "Now " + name + ". " + about
	}
	add(control{name: "color", label: "Color", about: about, now: now, options: withOption(color, now, now), trial: true}, "cm", func(s shows, to string) bool {
		return s.ColorManagementPreset == to
	})
	locked := ""
	if !strings.HasPrefix(m.ColorManagementPreset, "hdr") {
		locked = "Choose HDR as the color first"
	}
	near := func(is float64, to string) bool { v, _ := strconv.ParseFloat(to, 64); return abs(is-v) < 0.005 }
	percent := func(v float64) string { return decimal(math.Round(v * 100)) }
	add(control{
		name: "sdr_brightness", label: "Brightness of what isn't HDR", about: "The desktop can look dim while HDR is on.",
		now: percent(m.SDRBrightness), low: 50, high: 200, step: 5, unit: "%", locked: locked,
	}, "sdrbrightness", func(s shows, to string) bool { return near(s.SDRBrightness, to) })
	add(control{
		name: "sdr_saturation", label: "Saturation of what isn't HDR",
		now: percent(m.SDRSaturation), low: 50, high: 150, step: 5, unit: "%", locked: locked,
	}, "sdrsaturation", func(s shows, to string) bool { return near(s.SDRSaturation, to) })

	depth := func(format string) string {
		if strings.Contains(format, "2101010") {
			return "10"
		}
		return "8"
	}
	now = ruled("bitdepth")
	add(control{
		name: "depth", label: "Color depth", about: "Now " + depth(m.CurrentFormat) + " bits for each color. More has smoother gradients.",
		now: now, options: options(byDefault, inDisplaySettings, "8", "8 bits", "10", "10 bits"), trial: true,
	}, "bitdepth", func(s shows, to string) bool { return depth(s.CurrentFormat) == to })

	now = ruled("vrr")
	c := control{
		name: "variable_rate", label: "Variable refresh rate", about: "The display waits for each frame. Smoother, but some flicker.",
		now: now, options: options(byDefault, inDisplaySettings, "0", "Off", "2", "In full screen", "3", "In full screen, for video and games", "1", "Always"), trial: true,
	}
	if !m.HardwareDetails.VRRCapable {
		c.locked = "This display doesn't have it"
	}
	add(c, "vrr", whatever)

	now = ruled("icc")
	profiles := options(byDefault, "None from Atmos")
	for _, file := range colorProfiles(h) {
		profiles = append(profiles, Option{Value: file, Label: strings.TrimSuffix(path.Base(file), path.Ext(file))})
	}
	c = control{
		name: "profile", label: "Color profile", about: "An ICC file for this display. It replaces the color above.",
		now: now, options: withOption(profiles, now, path.Base(now)), trial: true,
	}
	if len(profiles) == 1 && now == byDefault {
		c.locked = "Put an ICC file in ~/.local/share/icc first"
	}
	add(c, "icc", whatever)
	return out
}

// rule sets one thing of a display, and leaves its size and place alone. Hyprland makes the rules for one output
// into one, so mostly it is enough to say just that. Where the only other rule is for every display, this one would
// replace it whole, so then it has all of it.
func (m shows) rule(h *Host, field, to string, is func(shows, string) bool) error {
	setting := displaySetting(m.Name, field)
	if to == byDefault {
		return configure(h, setting, "", nil)
	}
	value := to
	switch field {
	case "cm", "icc":
		value = luaText(to)
	case "sdrbrightness", "sdrsaturation":
		v, err := strconv.ParseFloat(to, 64)
		if err != nil {
			return err
		}
		value = decimal(v / 100)
		to = value
	}
	applied := func(h *Host) bool {
		all, _ := showing(h)
		i := slices.IndexFunc(all, func(s shows) bool { return s.Name == m.Name })
		if i < 0 || all[i].Disabled {
			return false
		}
		s := all[i]
		same := s.mode() == m.mode() && abs(s.Scale-m.Scale) < 0.01 && s.Transform == m.Transform && s.X == m.X && s.Y == m.Y
		return same && is(s, to)
	}
	short := fmt.Sprintf("hl.monitor({ output = %s, %s = %s })", luaText(m.Name), field, value)
	err := configure(h, setting, short, applied)
	if err == nil {
		return nil
	}
	whole := fmt.Sprintf(`hl.monitor({ output = %s, mode = %s, position = "%.0fx%.0f", scale = %s, transform = %d, %s = %s })`,
		luaText(m.Name), luaText(m.mode().String()), m.X, m.Y, decimal(m.Scale), m.Transform, field, value)
	if configure(h, setting, whole, applied) != nil {
		return err
	}
	return nil
}

const inDisplaySettings = "As in your display settings"

var presets = map[string]string{
	"srgb": "sRGB", "wide": "Wide (BT.2020)", "edid": "From the display", "hdr": "HDR", "hdredid": "HDR, from the display", "auto": "Automatic",
	"dcip3": "DCI-P3", "dp3": "Display P3", "adobe": "Adobe RGB",
}

func showing(h *Host) (all []shows, err error) {
	err = h.Hyprland(allMonitors, &all)
	return all, err
}

func filmControls(h *Host) ([]control, error) {
	all, err := showing(h)
	if err != nil {
		return nil, err
	}
	var out []control
	for _, m := range all {
		if !m.Disabled {
			out = append(out, m.controls(h)...)
		}
	}
	if len(out) == 0 {
		return nil, Lacks("display")
	}
	return out, nil
}

func colorProfiles(h *Host) []string {
	var out []string
	for _, folder := range []string{h.Home(".local/share/icc"), h.Home(".color/icc"), "/usr/share/color/icc"} {
		names, _ := h.List(folder)
		for _, name := range names {
			if ext := strings.ToLower(path.Ext(name)); ext == ".icc" || ext == ".icm" {
				out = append(out, folder+"/"+name)
			}
		}
	}
	return out
}

func displaySetting(output, field string) string { return "monitor." + output + "." + field }

// displayRule is what Atmos has set of a display, or "".
func displayRule(h *Host, output, field string) string {
	_, value, ok := strings.Cut(hyprLine(h, displaySetting(output, field)), ", "+field+" = ")
	value, _, closed := strings.Cut(value, " })")
	if !ok || !closed {
		return ""
	}
	var text string
	if json.Unmarshal([]byte(value), &text) == nil { // Lua's text is written the same way here
		return text
	}
	return value
}
