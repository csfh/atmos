package rows

import (
	"fmt"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Hooks are the scripts that run when something happens, each of which can be turned off, edited or removed.
func Hooks(m machine.Machine) []view.Entry {
	return each(m, "hooks.scripts", func(r metric.Row) view.Entry {
		path := r.Text("path")
		return view.Entry{
			Key: path, Title: r.Text("title"), Detail: view.Details(Happens(r.Text("event"))),
			Switch: flips("Runs", r.Flag("on"), func(on bool) view.Call {
				return view.Run("hooks.set", view.Args{"path": path, "on": on}, path)
			}),
			Buttons: []view.Button{press("Edit", view.Run("hooks.edit", view.Args{"path": path}, path))},
			Asides: []view.Button{confirmed("Remove", "Moves the script to the trash.",
				view.Run("hooks.remove", view.Args{"path": path}, path), "the script")},
		}
	})
}

// Happens is when the scripts of an event run, in words. Other programs have events of their own.
func Happens(event string) string {
	switch event {
	case "battery-low":
		return "When the battery is low"
	case "font-set":
		return "When the font changes"
	case "post-boot":
		return "When the desktop starts"
	case "post-update":
		return "After an Omarchy update"
	case "pre-refresh-pacman":
		return "When the package sources are reset"
	case "theme-set":
		return "When the theme changes"
	}
	return fmt.Sprintf("When a program runs “%s”", event)
}
