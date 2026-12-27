package rows

import (
	"fmt"
	"strconv"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// keepOpen is the switch that keeps a workspace when it is empty.
const keepOpen = "Keep open when empty"

// Workspaces are the ten workspaces that the keys reach, and any other that has a rule. Each says what windows it has,
// and where it is kept.
func Workspaces(m machine.Machine) []view.Entry {
	displays := m.Rows("displays.connected")
	if len(displays) == 0 {
		return nil
	}
	rules, open := m.Rows("workspaces.rules"), m.Rows("workspaces.open")
	var names []string
	for n := 1; n <= 10; n++ {
		names = append(names, strconv.Itoa(n))
	}
	for _, r := range rules {
		if n, err := strconv.Atoi(r.Text("workspace")); err == nil && n > 10 {
			names = append(names, r.Text("workspace"))
		}
	}
	var all []view.Entry
	for _, name := range names {
		all = append(all, workspace(name, rules, open, displays))
	}
	return all
}

// workspace is one workspace, with its rule if it has one.
func workspace(name string, rules, open, displays []metric.Row) view.Entry {
	var rule metric.Row
	for _, r := range rules {
		if r.Text("workspace") == name {
			rule = r
		}
	}
	entry := view.Entry{Key: name, Title: "Workspace " + name, Detail: windowsOf(name, open)}
	display, persistent := rule.Text("display"), rule.Flag("persistent")
	if rule != nil && !rule.Flag("removable") && (persistent || display != "") {
		entry.Value = placeOf(display, displays) + ", set in your own configuration"
		return entry
	}
	assign := func(display string, kept bool) view.Call {
		return view.Run("workspaces.assign", view.Args{"workspace": name, "display": display, "persistent": kept}, name)
	}
	release := view.Run("workspaces.release", view.Args{"workspace": name}, name)
	// Of one display there is nothing to choose, except for a workspace that is on one that is gone.
	if only := displays[0].Text("name"); len(displays) == 1 && (display == "" || display == only) {
		entry.Switch = onlyDisplay(only, persistent, assign, release)
		return entry
	}
	options := []metric.Option{{Value: "-", Label: "Any display"}}
	for _, d := range displays {
		options = append(options, metric.Option{Value: d.Text("name"), Label: d.Text("called")})
	}
	now := display
	if now == "" {
		now = "-"
	}
	entry.Picks = []view.Pick{{
		Label: "Display", Now: now, Options: options, Into: "display",
		Does:  view.Run("workspaces.assign", view.Args{"workspace": name, "persistent": persistent}, name),
		Other: map[string]view.Call{"-": release},
	}}
	entry.Switch = anyDisplay(display, persistent, assign)
	return entry
}

// windowsOf is how many windows a workspace has, and which apps they are.
func windowsOf(name string, open []metric.Row) view.Detail {
	var windows int
	var apps string
	for _, w := range open {
		if w.Text("name") == name {
			windows, apps = int(w.Number("windows")), w.Text("apps")
		}
	}
	switch windows {
	// It has as many lines as with windows, so that nothing below it moves as they come and go.
	case 0:
		return view.Details("No windows")
	case 1:
		return view.Details("1 window", apps)
	}
	return view.Details(fmt.Sprintf("%d windows", windows), apps)
}

// onlyDisplay is the switch of a workspace when there is one display: it is kept open there, or released.
func onlyDisplay(only string, persistent bool, assign func(string, bool) view.Call, release view.Call) *view.Switch {
	return flips(keepOpen, persistent, func(on bool) view.Call {
		if persistent {
			return release
		}
		return assign(only, on)
	})
}

// anyDisplay is the switch of a workspace on several displays: locked until one is chosen, and then kept open there.
func anyDisplay(display string, persistent bool, assign func(string, bool) view.Call) *view.Switch {
	if display == "" {
		return locked(keepOpen, "Choose a display first")
	}
	return flips(keepOpen, persistent, func(on bool) view.Call { return assign(display, on) })
}

// placeOf is the name of the display that a workspace is kept on.
func placeOf(display string, displays []metric.Row) string {
	for _, d := range displays {
		if d.Text("name") == display {
			return d.Text("called")
		}
	}
	if display == "" {
		return "Kept open"
	}
	return display
}
