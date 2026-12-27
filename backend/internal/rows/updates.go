package rows

import (
	"fmt"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Updates are the packages that have a newer version than the one in use, from it to that.
func Updates(m machine.Machine) []view.Entry {
	return each(m, "software.updates", func(r metric.Row) view.Entry {
		name := r.Text("name")
		was, to := r.Text("version"), r.Text("available")
		// Only packaged anew: then what tells them apart is what was left out.
		old, now := version(was), version(to)
		if old == now {
			old, now = tail(was), tail(to)
		}
		if old == now {
			old, now = was, to
		}
		var restart string
		if r.Flag("restart") {
			restart = "Needs a restart"
		}
		return view.Entry{
			Key: name, Title: name, Version: true, Value: old + view.Arrow + now, Newer: newer(old, now),
			Detail: view.Details(restart, described(name, r.Text("about"))),
		}
	})
}

// Waiting is how many updates there are, as it stands beside the button that installs them.
func Waiting(updates int) string {
	switch updates {
	case 0:
		return "Up to date"
	case 1:
		return "1 update"
	}
	return fmt.Sprintf("%d updates", updates)
}
