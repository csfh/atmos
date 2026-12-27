package drawings

import (
	"cmp"
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Screen is a desktop in small, as the settings say.
type Screen struct {
	Reading bool   `json:"reading,omitempty"`
	Label   string `json:"label"`
	// Settings are what it looks like, by name. One whose slider is moved is drawn as that says meanwhile.
	Settings map[string]any `json:"settings"`
	// Colors are those of the theme in use, which all of it is in. It is nil where they aren't known.
	Colors *view.Colors `json:"colors,omitempty"`
	// Wallpaper is the file of the picture on it in small, if there is one.
	Wallpaper string `json:"wallpaper,omitempty"`
	// Bar are the marks of what is on the bar, in its three parts. Without them it only shows the workspaces.
	Bar *[3][]Sign `json:"bar,omitempty"`
	// Dock are the files with the icons of the apps in the dock, some of them empty. It is nil where there is no dock.
	Dock []string `json:"dock,omitempty"`
}

// Sign stands for a widget on the bar, without saying which it is.
type Sign struct {
	Of string `json:"of"`
	// Kind is "workspaces", "words", "word" or "icon".
	Kind string `json:"kind"`
}

// drawn are the settings that can be seen.
var drawn = []string{
	"bar.position", "bar.visible", "bar.width", "bar.height", "bar.background", "windows.blur", "windows.blur_size",
	"windows.gaps_in", "windows.gaps_out", "windows.layout", "windows.border", "windows.rounding", "windows.transparency",
}

// Windows is the desktop where only its windows matter.
func Windows(m machine.Machine) any {
	return screen(m, "Preview of the bar, window spacing, borders, and tiling")
}

// Desktop is one with all that is on its bar, and its dock.
func Desktop(m machine.Machine) any {
	out := screen(m, "Preview of the bar, the dock, and the windows")
	if m.Read("bar.widgets") {
		out.Bar = signs(m.Rows("bar.widgets"))
	}
	out.look(m, "dock.visibility", "dock.position", "dock.background")
	if shown, ok := m.Text("dock.visibility"); ok && shown != "off" {
		out.Dock = docked(m)
	}
	return out
}

func screen(m machine.Machine, label string) Screen {
	out := Screen{Label: label, Settings: map[string]any{}, Colors: themed(m), Wallpaper: wallpaper(m)}
	// Until these are known it would show another desktop, and then change it.
	out.Reading = pending(m, "appearance.theme", "appearance.themes", "windows.layout", "windows.gaps_in", "windows.gaps_out", "bar.position")
	out.look(m, drawn...)
	return out
}

func (s Screen) look(m machine.Machine, settings ...string) {
	for _, name := range settings {
		if value := m.Value(name); value != nil {
			s.Settings[name] = value
		}
	}
}

func wallpaper(m machine.Machine) string {
	now, _ := m.Text("appearance.wallpaper")
	for _, picture := range m.Rows("appearance.wallpapers") {
		if picture.Text("file") == now {
			return picture.Text("preview")
		}
	}
	return ""
}

func signs(widgets []metric.Row) *[3][]Sign {
	widgets = slices.DeleteFunc(slices.Clone(widgets), func(r metric.Row) bool { return !r.Flag("on") })
	slices.SortStableFunc(widgets, func(a, b metric.Row) int { return cmp.Compare(a.Number("at"), b.Number("at")) })
	var out [3][]Sign
	for i, sections := range [][]string{{"left"}, {"centerBegin", "center", "centerEnd"}, {"right"}} {
		out[i] = []Sign{}
		for _, section := range sections {
			for _, r := range widgets {
				if r.Text("section") == section {
					out[i] = append(out[i], Sign{r.Text("id"), signOf(r.Text("id"))})
				}
			}
		}
	}
	return &out
}

func signOf(widget string) string {
	switch widget[strings.LastIndex(widget, ".")+1:] {
	case "workspaces":
		return "workspaces"
	case "clock", "active-window":
		return "words"
	case "weather", "elsewhen":
		return "word"
	}
	return "icon"
}

// docked are the icons in the dock. The button of all apps is first and has none, and nor do the few that stand for
// those that aren't known.
func docked(m machine.Machine) []string {
	const few, most = 6, 12
	pinned := m.Rows("dock.pinned")
	if len(pinned) == 0 && m.State("dock.pinned") != metric.OK {
		return make([]string, few)
	}
	icons := map[string]string{}
	for _, app := range m.Rows("apps.installed") {
		icons[app.Text("id")] = app.Text("icon")
	}
	out := []string{""}
	for _, app := range pinned {
		out = append(out, icons[app.Text("id")])
	}
	return out[:min(len(out), most)]
}
