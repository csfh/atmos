package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Apps are the installed apps, each with what it does when it is opened, what starts it at login, and its menu.
func Apps(m machine.Machine) []view.Entry {
	return each(m, "apps.installed", func(r metric.Row) view.Entry {
		id, name := r.Text("id"), r.Text("name")
		entry := view.Entry{
			Key: id, Title: name, Mark: view.App(r.Text("icon")),
			Detail:  view.Details(described(name, r.Text("comment"))),
			Buttons: []view.Button{press("Open", view.Run("apps.open", view.Args{"id": id}, id))},
			Switch: flips("Starts at login", r.Flag("at_login"), func(on bool) view.Call {
				return view.Run("apps.set_startup", view.Args{"id": id, "on": on}, id)
			}),
		}
		entry.Asides = []view.Button{shortcut(r)}
		if pin, ok := pinAside(m, id); ok {
			entry.Asides = append(entry.Asides, pin)
		}
		if remove, ok := uninstall(r); ok {
			entry.Asides = append(entry.Asides, remove)
		}
		return entry
	})
}

// shortcut adds a shortcut that opens an app. Only the keys are left to choose.
func shortcut(r metric.Row) view.Button {
	name := r.Text("name")
	does := view.Run("keys.add_shortcut", view.Args{"command": r.Text("command"), "name": name}, name)
	b := asked("Add shortcut", "Opens "+name+" when you press the keys.", does,
		view.Field{Name: "keys", Label: "Keys", Example: "Super + Shift + R"},
		view.Field{Name: "name", Label: "Name"},
		view.Field{Name: "command", Label: "Command", Long: true})
	b.Asks.Title = "Add a shortcut for " + name
	return b
}

// uninstall takes an app away in the way that it is installed. It is asked about first, and says what that does.
func uninstall(r metric.Row) (view.Button, bool) {
	id, name, way := r.Text("id"), r.Text("name"), r.Text("uninstalls")
	var tells string
	switch way {
	case "":
		return view.Button{}, false
	case "web app":
		tells = "This removes the web app from this machine. Your account and data on the website stay."
	case "Flatpak app":
		tells = "Opens a terminal window that shows what is removed before you confirm. The app's own data stays in your home folder."
	case "launcher":
		tells = "Moves the launcher to the trash, so that the app is no longer listed. Nothing else is removed."
	case "terminal app":
		tells = "This removes the app's launcher. The program it opens stays installed."
	default:
		tells = "Opens a terminal window that asks for your password. It shows what else is removed before you confirm."
	}
	does := view.Run("apps.uninstall", view.Args{"id": id}, id)
	if way == "launcher" {
		b := confirmed("Remove launcher", tells, does)
		b.Asks.Title = "Remove the launcher of " + name + "?"
		return b, true
	}
	return confirmed("Uninstall", tells, does), true
}
