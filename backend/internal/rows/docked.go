package rows

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Docked are the apps that are always in the dock, in its order, and first a way to add one of the others.
func Docked(m machine.Machine) []view.Entry {
	if m.State("dock.pinned") == metric.Unavailable {
		// There is no dock to add one to.
		return nil
	}
	pins := pinned(m)
	apps := m.Rows("apps.installed")
	var options []metric.Option
	for _, app := range apps {
		if id := app.Text("id"); !slices.Contains(pins, id) {
			options = append(options, metric.Option{Value: id, Label: app.Text("name"), Icon: app.Text("icon")})
		}
	}
	add := view.Entry{Key: "add", Title: "Add an app", Mark: view.OnPage("applications"), Picks: []view.Pick{{
		Label: "App", Now: "Choose an app", Options: options, Does: view.Run("dock.pin", nil), Into: "id",
		Plain: "app", Find: "apps",
		Other: perValue(options, func(id string) view.Call { return view.Run("dock.pin", view.Args{"id": id}, id) }),
	}}}
	all := []view.Entry{add}
	for _, id := range pins {
		all = append(all, dockedApp(id, apps))
	}
	return all
}

// dockedApp is an app of the dock, which can be moved among the others and taken out of the dock.
func dockedApp(id string, apps []metric.Row) view.Entry {
	moves := view.Run("dock.move", view.Args{"id": id}, id)
	entry := view.Entry{Key: id, Title: id, Moves: &moves, Tells: []string{moves.Key}}
	installed := false
	for _, app := range apps {
		if app.Text("id") == id {
			entry.Title, entry.Mark = app.Text("name"), view.App(app.Text("icon"))
			installed = true
		}
	}
	if !installed {
		entry.Mark = view.App("")
		if len(apps) > 0 {
			entry.Detail = view.Details("Not an installed app")
		}
	}
	entry.Buttons = []view.Button{press("Remove", view.Run("dock.unpin", view.Args{"id": id}, id))}
	return entry
}

// perValue is what each of these choices does, for the choosing of a picker that has a call of its own.
func perValue(options []metric.Option, does func(string) view.Call) map[string]view.Call {
	all := map[string]view.Call{}
	for _, o := range options {
		all[o.Value] = does(o.Value)
	}
	return all
}
