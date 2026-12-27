package metrics

import (
	"cmp"
	"regexp"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	controls{table: "camera.controls", action: "camera.set", every: 5 * time.Second, read: cameraControls}.offer()
}

// lens is a control that webcams have, by the name that Linux gives it. A number stands for so many of its steps
// in what people read: a turn is in seconds of an arc, of which 3600 are a degree.
type lens struct {
	name, label, about, unit string
	per                      float64
	// off is what a switch writes for off, and on for on, where that isn't 0 and 1.
	on, off string
	labels  map[string]string
	// by is what does it by itself, and until when it can't be set.
	by string
}

func (l lens) control(camera camera, f found) (control, bool) {
	c := control{device: camera.id, title: camera.title, name: l.name, label: l.label, about: l.about, unit: l.unit}
	per := cmp.Or(l.per, 1)
	number := func(key string) float64 { v, _ := strconv.ParseFloat(f.values[key], 64); return v }
	raw := func(to string) string { return to }
	on, off := cmp.Or(l.on, "1"), cmp.Or(l.off, "0")
	low, high := number("min"), number("max")
	switch {
	case f.kind == "bool", l.on != "", f.kind == "int" && low == 0 && high == 1:
		c.now = onOff(f.values["value"] != off)
		raw = func(to string) string { return map[string]string{"on": on, "off": off}[to] }
	case f.kind == "menu":
		for _, o := range f.items {
			c.options = append(c.options, Option{Value: o.Value, Label: cmp.Or(l.labels[o.Label], o.Label)})
		}
		c.now = f.values["value"]
	case f.kind == "int" && high > low:
		c.low, c.high, c.step = low/per, high/per, max(number("step"), 1)/per
		c.now = decimal(round(number("value")/per, 3))
		raw = func(to string) string {
			v, _ := strconv.ParseFloat(to, 64)
			return decimal(round(v*per, 0))
		}
	default:
		return c, false
	}
	if l.by != "" && f.values["inactive"] == "true" {
		c.locked = l.by
	}
	c.write = func(h *Host, to string) error {
		if err := setLens(h, camera, l.name, raw(to)); err != nil {
			return err
		}
		return rememberLens(h, camera, l.name, raw(to))
	}
	return c, true
}

var lenses = []lens{
	{name: "zoom_absolute", label: "Zoom", unit: "%"},
	{name: "pan_absolute", label: "Pan", about: "Moves the picture left or right. Most webcams have to be zoomed in first.", unit: "°", per: 3600},
	{name: "tilt_absolute", label: "Tilt", about: "Moves the picture up or down. Most webcams have to be zoomed in first.", unit: "°", per: 3600},
	{name: "focus_automatic_continuous", label: "Automatic focus"},
	{name: "focus_absolute", label: "Focus", about: "Low is far away, and high is close.", by: "Turn off automatic focus first"},
	{name: "auto_exposure", label: "Automatic exposure", on: "3", off: "1"},
	{name: "exposure_time_absolute", label: "Exposure time", about: "Longer is brighter, and blurs what moves.", unit: " ms", per: 10, by: "Turn off automatic exposure first"},
	{name: "exposure_dynamic_framerate", label: "Fewer frames in low light", about: "The picture is brighter, and less smooth."},
	{name: "gain", label: "Gain", about: "Brighter, with more noise."},
	{name: "backlight_compensation", label: "Backlight compensation", about: "For a window or a lamp behind you."},
	{name: "white_balance_automatic", label: "Automatic white balance"},
	{name: "white_balance_temperature", label: "White balance", unit: " K", by: "Turn off automatic white balance first"},
	{name: "brightness", label: "Brightness"},
	{name: "contrast", label: "Contrast"},
	{name: "saturation", label: "Saturation"},
	{name: "sharpness", label: "Sharpness"},
	{name: "power_line_frequency", label: "Flicker from lamps", about: "As your mains: 60 Hz in most of America, else mostly 50 Hz.",
		labels: map[string]string{"Disabled": "Off"}},
}

var (
	lensLine = regexp.MustCompile(`^\s*(\w+) 0x[0-9a-f]+ \((\w+)\)\s*:(.*)$`)
	lensItem = regexp.MustCompile(`^\s+(\d+): (.+)$`)
)

// found is a control as v4l2-ctl tells of it.
type found struct {
	kind   string
	values map[string]string
	items  []Option
}

func lensesOf(out string) map[string]found {
	all, last := map[string]found{}, ""
	for l := range strings.Lines(out) {
		l = strings.TrimRight(l, "\n")
		if m := lensLine.FindStringSubmatch(l); m != nil {
			f := found{kind: m[2], values: map[string]string{}}
			for word := range strings.FieldsSeq(m[3]) {
				if key, value, ok := strings.Cut(word, "="); ok {
					f.values[key] = strings.TrimSuffix(value, ",")
				}
			}
			f.values["inactive"] = strconv.FormatBool(strings.Contains(m[3], "inactive"))
			last = m[1]
			all[last] = f
		} else if m := lensItem.FindStringSubmatch(l); m != nil && last != "" {
			f := all[last]
			f.items = append(f.items, Option{Value: m[1], Label: m[2]})
			all[last] = f
		}
	}
	return all
}

func cameraControls(h *Host) ([]control, error) {
	all := cameras(h)
	if len(all) == 0 {
		return nil, Lacks("webcam")
	}
	if !h.Has("v4l2-ctl") {
		return nil, Absent("v4l2-ctl, from the package v4l-utils, is not installed")
	}
	var out []control
	var problem error
	for _, camera := range all {
		said, err := h.Command("v4l2-ctl", "-d", camera.file, "--list-ctrls-menus")
		if err != nil {
			problem = err
			continue
		}
		had := lensesOf(said)
		for _, l := range lenses {
			if f, ok := had[l.name]; ok {
				if c, ok := l.control(camera, f); ok {
					out = append(out, c)
				}
			}
		}
	}
	if len(out) == 0 && problem != nil {
		return nil, problem
	}
	return out, nil
}

func setLens(h *Host, c camera, name, raw string) error {
	return h.Run("v4l2-ctl", "-d", c.file, "--set-ctrl", name+"="+raw)
}
