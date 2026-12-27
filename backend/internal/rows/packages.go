package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Packages are the installed packages, with what they are for, their version and the room that they take.
func Packages(m machine.Machine) []view.Entry {
	return each(m, "software.packages", func(r metric.Row) view.Entry {
		name, size := r.Text("name"), r.Number("size")
		// Nothing takes no room: then it isn't known.
		var amount string
		if size > 0 {
			amount = words.Storage(size)
		}
		return view.Entry{
			Key: name, Title: name, Detail: view.Details(described(name, r.Text("about"))),
			Value: version(r.Text("version")), Version: true, Amount: &amount, Weight: size,
			Buttons: []view.Button{confirmed("Remove",
				"Opens a terminal window that asks for your password and removes the package.",
				view.Run("software.remove", view.Args{"name": name}, name), "the package")},
		}
	})
}
