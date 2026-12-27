package pages

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/metrics"
	"github.com/csfh/atmos/backend/internal/view"
)

// elsewhere is what actions did that can be asked for on other pages than the one that shows it.
var elsewhere = map[string]struct {
	page string
	key  func(metric.Args) string
	says func(machine.Machine, metric.Args) string
}{
	"dock.pin": {"bar", docked, func(m machine.Machine, a metric.Args) string {
		return appName(m, a.Text("id")) + " was added to the dock"
	}},
	"dock.unpin": {"bar", docked, func(m machine.Machine, a metric.Args) string {
		return appName(m, a.Text("id")) + " was removed from the dock"
	}},
	"keys.add_shortcut": {"keybindings", newShortcut, func(_ machine.Machine, a metric.Args) string {
		keys, _ := metrics.ShortcutKeys(a.Text("keys"))
		return keys + " was added as a shortcut for " + a.Text("name")
	}},
}

// docked is what the row of an app in the dock tells of.
func docked(a metric.Args) string { return "dock.move " + a.Text("id") }

// newShortcut is the same for a shortcut of the user's own.
func newShortcut(a metric.Args) string {
	keys, _ := metrics.ShortcutKeys(a.Text("keys"))
	return "keys.remove_shortcut " + keys
}

// Ran is what to say of an action that was done with these arguments.
func Ran(m machine.Machine, action string, args metric.Args, done metric.Done) view.Outcome {
	out := Outcome(done)
	if len(done.Would) > 0 {
		out.Next = load(args, done.Would)
	}
	if told, ok := elsewhere[action]; ok && !out.Short {
		out.At, out.Of = &view.Place{Page: told.page, Key: told.key(args)}, Label(told.page)
		out.Elsewhere = told.says(m, args)
	}
	return out
}
