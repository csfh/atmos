package rows

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Channels are where Omarchy's releases come from. The one in use has no button.
func Channels(m machine.Machine) []view.Entry {
	return each(m, "system.channels", func(r metric.Row) view.Entry {
		id := r.Text("id")
		name, about := words.Channel(id)
		entry := view.Entry{Key: id, Title: name, Detail: view.Details(about)}
		if r.Flag("on") {
			entry.Value = "In use"
			return entry
		}
		switched := confirmed("Switch",
			"Moves Omarchy and every package to the versions of this channel. Opens a terminal window that asks for your password.",
			view.Run("system.set_channel", view.Args{"channel": id}, id))
		switched.Asks.Title = "Switch to the " + strings.ToLower(name) + " channel?"
		entry.Buttons = []view.Button{switched}
		return entry
	})
}
