package rows

import (
	"strconv"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// The controls that devices have, such as the zoom of a webcam. Only the device knows which there are and how far they
// go, so they are listed, all in the same way, with one action that sets them.
var (
	SoundCards       = controls("audio.cards")
	Webcams          = controls("camera.controls")
	DisplayControls  = controls("displays.controls")
	FilmDisplays     = controls("film.displays")
	GraphicsControls = controls("graphics.controls")
	Thunderbolt      = controls("hardware.thunderbolt")
	Usb              = controls("hardware.usb")
	Connections      = controls("network.controls")
)

// Controls are the tables of these, by the action that sets one of each.
var Controls = map[string]string{
	"audio.set_card":           "audio.cards",
	"camera.set":               "camera.controls",
	"displays.set_control":     "displays.controls",
	"film.set_display":         "film.displays",
	"graphics.set":             "graphics.controls",
	"hardware.set_thunderbolt": "hardware.thunderbolt",
	"hardware.set_usb":         "hardware.usb",
	"network.set_control":      "network.controls",
}

func controls(table string) func(machine.Machine) []view.Entry {
	var set string
	for action, of := range Controls {
		if of == table {
			set = action
		}
	}
	return func(m machine.Machine) []view.Entry {
		all := each(m, table, func(r metric.Row) view.Entry { return control(r, set) })
		var groups []group
		for i, r := range m.Rows(table) {
			if device := r.Text("device"); len(groups) == 0 || groups[len(groups)-1].name != device {
				groups = append(groups, group{i, device, r.Text("title")})
			}
		}
		// With a single control for each device, the name of that is all there is to tell.
		if len(groups) == len(all) && len(all) > 1 {
			for i, g := range groups {
				all[i].Title, all[i].Apart = g.title, ""
			}
			return all
		}
		head(all, groups)
		return all
	}
}

func control(r metric.Row, set string) view.Entry {
	id, value := r.Text("id"), r.Text("value")
	to := func(value string) view.Call { return view.Run(set, view.Args{"id": id, "to": value}, id) }
	entry := view.Entry{Key: id, Title: r.Text("label"), Apart: r.Text("title"), Explains: true}
	if first := r.Text("locked"); first != "" {
		entry.Detail = view.Details(strings.TrimRight(first, ".") + ".")
		entry.Value = shown(r)
		return entry
	}
	entry.Detail = view.Details(r.Text("about"))
	options, _ := r["options"].([]metric.Option)
	switch r.Text("kind") {
	case "choice":
		entry.Picks = []view.Pick{{Now: value, Options: options, Does: view.Run(set, view.Args{"id": id}, id), Into: "to"}}
	case "level":
		entry.Slide = &view.Slide{
			Name: r.Text("label") + " of " + r.Text("title"),
			Scale: view.Scale{
				Min: r.Number("low"), Max: r.Number("high"), Step: r.Number("step"),
				Write: words.Format{Decimals: 3, Short: true, Unit: r.Text("unit")},
			},
			Does: view.Run(set, view.Args{"id": id}, id), Into: "to", AsText: true,
		}
		if now, err := strconv.ParseFloat(value, 64); err == nil {
			entry.Slide.Value = &now
		}
	default:
		entry.Switch = flips("", value == "on", func(on bool) view.Call {
			if on {
				return to("on")
			}
			return to("off")
		})
	}
	return entry
}

// shown is the value of a control in words.
func shown(r metric.Row) string {
	value := r.Text("value")
	switch r.Text("kind") {
	case "choice":
		options, _ := r["options"].([]metric.Option)
		for _, o := range options {
			if o.Value == value {
				return o.Label
			}
		}
		return value
	case "level":
		return value + r.Text("unit")
	}
	return words.Raised(value)
}
