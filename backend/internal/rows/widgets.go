package rows

import (
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Widgets are what there is for the bar, whether it comes with Omarchy or was added.
func Widgets(m machine.Machine) []view.Entry {
	rows := m.Rows("bar.widgets")
	noTray := slices.ContainsFunc(rows, func(r metric.Row) bool { return r.Text("id") == "omarchy.tray" && !r.Flag("on") })
	return each(m, "bar.widgets", func(r metric.Row) view.Entry { return widget(r, noTray) })
}

// widget is a widget of the bar. What is in the drawer of the tray can't be seen while the tray is off.
func widget(r metric.Row, noTray bool) view.Entry {
	id, name := r.Text("id"), r.Text("name")
	var about string
	switch known, ok := widgetAbout[id]; {
	case r.Text("replaces") != "":
		about = "Replaces the widget " + r.Text("replaces")
	case ok:
		about = known
	default:
		about = described(name, r.Text("about"))
	}
	if r.Text("section") == "tray" {
		about = view.Details("In the system tray", about).String()
		if noTray {
			about = "Not visible while System tray is off"
		}
	}
	// A description that is only the name once more is not said.
	if strings.EqualFold(about, name) {
		about = ""
	}
	entry := view.Entry{
		Key: id, Title: name, Detail: view.Details(about),
		Switch: flips("On the bar", r.Flag("on"), func(on bool) view.Call {
			return view.Run("bar.set_widget", view.Args{"id": id, "on": on}, id)
		}),
	}
	if r.Flag("own") {
		remove := confirmed("Remove", "Moves its plugin to the trash. Its place on the bar and its settings are forgotten.",
			view.Run("bar.remove_plugin", view.Args{"id": id}, id), "the plugin")
		entry.Asides = []view.Button{remove}
	}
	return entry
}

// widgetAbout is what a widget of Omarchy shows, where its own words for that are for those who build them.
var widgetAbout = map[string]string{
	"omarchy.agents":          "Usage and limits of your AI subscriptions",
	"omarchy.audio":           "Volume, output device, and the volume of each program",
	"omarchy.bluetooth":       "Bluetooth devices, to connect and disconnect",
	"omarchy.camera":          "Picture settings, while a supported camera is in use",
	"omarchy.clock":           "Time and date, with a calendar",
	"omarchy.dropbox":         "Storage usage and recently synced files",
	"omarchy.elsewhen":        "Time in other cities",
	"omarchy.indicators":      "Icons for Do Not Disturb, night light, recordings, and more",
	"omarchy.keyboard-layout": "Current keyboard layout",
	"omarchy.media":           "What is playing, with playback controls",
	"omarchy.menu":            "Opens the Omarchy menu",
	"omarchy.microphone":      "Whether the microphone is muted",
	"omarchy.mv7plus":         "Microphone settings, while a Shure MV7+ is connected",
	"omarchy.network":         "Wi-Fi networks and the connection",
	"omarchy.system-update":   "Shows when an update of Omarchy is available",
	"omarchy.tailscale":       "Tailscale connection and your other machines",
	"omarchy.tray":            "Icons of programs that run in the background",
	"omarchy.weather":         "Current weather, with a forecast",
	"omarchy.workspaces":      "Workspaces by number",
}
