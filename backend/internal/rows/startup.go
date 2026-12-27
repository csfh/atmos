package rows

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Startup are the apps that start at login, each with what it is for and the command that it runs.
func Startup(m machine.Machine) []view.Entry {
	return each(m, "apps.startup", func(r metric.Row) view.Entry {
		id, name := r.Text("id"), r.Text("name")
		// A command that is only the name once more is not said.
		command := r.Text("command")
		if strings.EqualFold(strings.TrimSpace(command), name) {
			command = ""
		}
		return view.Entry{
			Key: id, Title: name, Mark: view.App(r.Text("icon")), Code: command,
			Detail: view.Details(described(name, r.Text("comment")), command),
			Switch: flips("Starts at login", r.Flag("on"), func(on bool) view.Call {
				return view.Run("apps.set_startup", view.Args{"id": id, "on": on}, id)
			}),
		}
	})
}
