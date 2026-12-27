package rows

import (
	"cmp"
	"slices"
	"strconv"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Displays are the screens that are connected, as they stand in the drawing of the desktop, with those that are off
// last. Each that is on has what it can be set to.
func Displays(m machine.Machine) []view.Entry {
	rows := slices.Clone(m.Rows("displays.connected"))
	slices.SortStableFunc(rows, func(a, b metric.Row) int {
		return cmp.Or(cmpFlag(b.Flag("on"), a.Flag("on")), cmp.Compare(a.Number("x"), b.Number("x")),
			cmp.Compare(a.Number("y"), b.Number("y")))
	})
	// One alone has its brightness further down, where it needs no name.
	light := 0
	for _, r := range rows {
		if r.Flag("on") {
			light++
		}
	}
	var all []view.Entry
	for _, r := range rows {
		all = append(all, display(m, r, light > 1))
	}
	return all
}

// cmpFlag orders flags with those that are so after those that aren't.
func cmpFlag(a, b bool) int {
	switch {
	case a == b:
		return 0
	case a:
		return 1
	}
	return -1
}

// display is a screen, with what it is set to, and its brightness if that is for it alone to say.
func display(m machine.Machine, r metric.Row, light bool) view.Entry {
	name, title := r.Text("name"), r.Text("title")
	if title == "" {
		title = name
	}
	entry := view.Entry{Key: name, Title: title, Detail: view.Details(name)}
	if !r.Flag("on") {
		entry.Detail = view.Details(name, "Off")
		return entry
	}
	if light {
		// Two of the same make are told apart in what it is called.
		entry.Slide = brightness(m, name, cmp.Or(r.Text("called"), title))
	}
	set := func(action string) view.Call { return view.Run(action, view.Args{"display": name}, name) }
	list := func(column string) []metric.Option {
		options, _ := r[column].([]metric.Option)
		return options
	}
	entry.Picks = []view.Pick{
		{Label: "Resolution", Now: r.Text("mode"), Options: list("resolutions"), Does: set("displays.set_mode"), Into: "mode", Find: "resolutions"},
		{Label: "Refresh rate", Now: r.Text("mode"), Options: list("rates"), Does: set("displays.set_mode"), Into: "mode"},
		{Label: "Scale", Now: strconv.FormatFloat(r.Number("scale"), 'f', -1, 64), Options: list("scales"), Does: set("displays.set_scale"), Into: "scale"},
		{Label: "Rotation", Now: r.Text("rotation"), Options: list("rotations"), Does: set("displays.set_rotation"), Into: "rotation"},
	}
	return entry
}

// brightness is the slider of a screen's brightness, which is where it is reported.
func brightness(m machine.Machine, name, called string) *view.Slide {
	var now *float64
	for _, r := range m.Rows("displays.light") {
		if r.Text("name") == name {
			v := r.Number("brightness")
			now = &v
		}
	}
	return &view.Slide{
		Label: "Brightness", Name: "Brightness of " + called, Value: now, None: "Not reported by this display",
		Scale: scale("displays.brightness"),
		Does:  view.Run("displays.set_brightness", view.Args{"display": name}, name), Into: "brightness",
	}
}
