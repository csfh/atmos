package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// mcp is the command that starts the server that agents talk to.
const mcp = "atmos mcp"

// Agents are the agents that can be connected to this machine. Those that can't be connected by a switch say what to
// add to them by hand.
func Agents(m machine.Machine) []view.Entry {
	return each(m, "agents.installed", func(r metric.Row) view.Entry {
		id := r.Text("id")
		entry := view.Entry{Key: id, Title: r.Text("name"), Mark: view.App(r.Text("icon"))}
		if !r.Flag("can_connect") {
			entry.Detail = view.Details("Add " + mcp + " to its MCP servers yourself.")
			entry.Code = mcp
			entry.Buttons = []view.Button{{Label: "Copy command", Copies: mcp}}
			return entry
		}
		on := r.Flag("connected")
		entry.Switch = flips("Connected", on, func(to bool) view.Call {
			return view.Run("agents.connect", view.Args{"id": id, "on": to}, id)
		})
		return entry
	})
}
