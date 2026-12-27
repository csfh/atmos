package rows

import (
	"cmp"
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// hidden is in place of a value that others who see the window shouldn't.
const hidden = "Hidden, may be a password or key"

// Variables are the variables of the environment: those that were added here first, then those that settings files
// set, and then the others, such as those of a shell.
func Variables(m machine.Machine) []view.Entry {
	// What begins so is for a program's own use, or a shell's.
	rows := slices.Clone(m.Rows("environment.variables"))
	slices.SortStableFunc(rows, func(a, b metric.Row) int { return cmp.Compare(order(a), order(b)) })
	var all []view.Entry
	for _, r := range rows {
		all = append(all, variable(r))
	}
	groups := []group{}
	for _, g := range []struct {
		name, title string
		in          func(metric.Row) bool
	}{
		{"added", "Added variables", func(r metric.Row) bool { return r.Flag("mine") }},
		{"files", "Variables from settings files", func(r metric.Row) bool { return !r.Flag("mine") && inFile(r) }},
		{"other", "Other variables", func(r metric.Row) bool { return !r.Flag("mine") && !inFile(r) }},
	} {
		if at := slices.IndexFunc(rows, g.in); at >= 0 {
			groups = append(groups, group{at, g.name, g.title})
		}
	}
	head(all, groups)
	return all
}

// order is where a variable goes among those of its group: the ones of a program's own use last, and then those that
// begin with an underscore.
func order(r metric.Row) int {
	n := 0
	if !r.Flag("mine") {
		n += 4
	}
	if !inFile(r) {
		n += 2
	}
	if strings.HasPrefix(r.Text("name"), "_") {
		n++
	}
	return n
}

// inFile is whether a variable is set in a settings file, and where.
func inFile(r metric.Row) bool { _, there := r["file"]; return there }

func variable(r metric.Row) view.Entry {
	name, value, secret := r.Text("name"), r.Text("value"), r.Flag("secret")
	entry := view.Entry{Key: name, Title: name, Copies: value, Detail: view.Details(value), Hidden: secret}
	if secret {
		entry.Detail = view.Details(hidden)
	}
	if !r.Flag("mine") {
		if inFile(r) {
			entry.Value = r.Text("file")
			entry.Buttons = []view.Button{press("Edit file", view.Run("environment.edit", view.Args{"name": name}, name))}
		}
		return entry
	}
	field := view.Field{Name: "value", Label: "Value", Long: !secret, Secret: secret}
	change := asked("Change", "Applies to programs you open from now on.",
		view.Run("environment.set", view.Args{"name": name, "value": value}, name), field)
	change.Asks.Of = "the variable"
	entry.Buttons = []view.Button{change}
	// Hyprland sets variables as it reads its settings again, but forgets none.
	entry.Asides = []view.Button{confirmed("Remove", "Programs you open can still have this variable until you log in again.",
		view.Run("environment.remove", view.Args{"name": name}, name), "the variable")}
	return entry
}
