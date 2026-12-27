package metrics

import (
	"cmp"
	"context"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	controls{table: "camera.controls", action: "camera.set", every: 5 * time.Second, read: cameraControls}.offer()
	Register(Text{
		Name: "camera.connected", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			all := cameras(h)
			if len(all) == 0 {
				return "", Lacks("webcam")
			}
			names := make([]string, len(all))
			for i, c := range all {
				names[i] = c.title
			}
			return strings.Join(names, ", "), nil
		},
	})
	Attend(Duty{Name: "camera.remembered", Follows: []string{"camera.connected"}, Run: keepCameras})
}

// camera is a webcam. It mostly has several video devices, of which the first has its controls.
type camera struct{ id, title, file, plugged string }

func cameras(h *Host) []camera {
	var out []camera
	for _, name := range webcams(h) {
		title, _ := trimmed(h, videoDevices+name+"/name")
		number, _ := trimmed(h, videoDevices+name+"/dev")
		noted, _ := h.Text("/run/udev/data/c" + number)
		c := camera{id: name, title: cmp.Or(title, "Webcam"), file: "/dev/" + name}
		for l := range strings.Lines(noted) {
			if serial, ok := strings.CutPrefix(strings.TrimSpace(l), "E:ID_SERIAL="); ok {
				c.id = serial
			}
		}
		// It has another number each time that it is plugged in.
		if device, err := filepath.EvalSymlinks(h.Path(videoDevices + name + "/device")); err == nil {
			number, _ := os.ReadFile(filepath.Join(filepath.Dir(device), "devnum"))
			c.plugged = device + " " + strings.TrimSpace(string(number))
		}
		if !slices.ContainsFunc(out, func(had camera) bool { return had.id == c.id }) {
			out = append(out, c)
		}
	}
	return out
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

func setLens(h *Host, c camera, name, raw string) error {
	return h.Run("v4l2-ctl", "-d", c.file, "--set-ctrl", name+"="+raw)
}

// lensFile has what was set of each webcam. Most forget it once they are unplugged, so they are told again.
const lensFile = ".local/state/atmos/cameras.json"

func rememberLens(h *Host, c camera, name, raw string) error {
	return h.Edit(h.Home(lensFile), func(text string) (string, error) {
		all := map[string]map[string]string{}
		_ = json.Unmarshal([]byte(text), &all) // what can't be read is of no use
		if all[c.id] == nil {
			all[c.id] = map[string]string{}
		}
		all[c.id][name] = raw
		out, err := json.MarshalIndent(all, "", "  ")
		return string(out) + "\n", err
	})
}

// keepCameras tells each webcam what was set of it, whenever it is plugged in.
func keepCameras(ctx context.Context, h *Host) error {
	told := map[string]string{}
	for {
		h := h.Fresh()
		all := cameras(h)
		for _, c := range all {
			if told[c.id] == c.plugged {
				continue
			}
			told[c.id] = c.plugged
			if err := tellCamera(h, c); err != nil {
				return fmt.Errorf("%s: %w", c.title, err)
			}
		}
		for id := range told {
			if !slices.ContainsFunc(all, func(c camera) bool { return c.id == id }) {
				delete(told, id)
			}
		}
		select {
		case <-ctx.Done():
			return nil
		case <-time.After(5 * time.Second):
		}
	}
}

func tellCamera(h *Host, c camera) error {
	text, err := h.Text(h.Home(lensFile))
	if err != nil || text == "" {
		return err
	}
	var all map[string]map[string]string
	if err := json.Unmarshal([]byte(text), &all); err != nil {
		return nil // it is written anew with the next change
	}
	// What does something by itself comes before what it does, which could not be set else. What the webcam refuses isn't
	// tried again: that would also take back what was set with another program since.
	for _, l := range lenses {
		if raw, ok := all[c.id][l.name]; ok && l.by == "" {
			_ = setLens(h, c, l.name, raw)
		}
	}
	for _, l := range lenses {
		if raw, ok := all[c.id][l.name]; ok && l.by != "" {
			_ = setLens(h, c, l.name, raw) // refused while that is on
		}
	}
	return nil
}
