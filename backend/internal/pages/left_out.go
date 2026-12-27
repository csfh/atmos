package pages

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/rows"
	"github.com/csfh/atmos/backend/internal/view"
)

// leftOut is whether there is nothing to do or to say with an item for now.
func (i Item) leftOut(m machine.Machine) bool {
	switch i.kind {
	case view.Setting:
		return isApart(m, i.metric())
	case view.Press:
		return needless(m, i.run.action)
	case view.Note:
		return idle(m, i.label)
	case view.List:
		return isMoot(m, i.metric())
	}
	return false
}

// isApart is whether a setting is in a list instead, for each of several that have it.
func isApart(m machine.Machine, setting string) bool {
	if setting != "displays.brightness" {
		return false
	}
	on := 0
	for _, r := range m.Rows("displays.connected") {
		if r.Flag("on") {
			on++
		}
	}
	return on > 1
}

// Apart is where a setting is that is in a list instead: the key of that, and what it is called there.
func Apart(m machine.Machine, setting string) (list, label string, ok bool) {
	return listKey("displays.connected"), "Brightness", isApart(m, setting)
}

// needless is whether a button has no use on this machine: one display alone needs no telling apart.
func needless(m machine.Machine, action string) bool {
	switch action {
	case "displays.identify":
		return oneDisplay(m)
	case "disks.show_usage":
		// Without the program for it, no disk can be looked at.
		explorable := func(r metric.Row) bool { return r.Flag("explorable") }
		return m.State("disks.mounted") == metric.OK && !slices.ContainsFunc(m.Rows("disks.mounted"), explorable)
	}
	return false
}

// oneDisplay is whether there is one display alone. Those that are off count too, as they have a card.
func oneDisplay(m machine.Machine) bool { return len(m.Rows("displays.connected")) < 2 }

// idle is whether a note has nothing to be about: a single app of the dock can't be moved, and among several displays
// a workspace needs one before it can be kept open.
func idle(m machine.Machine, note string) bool {
	switch note {
	case moveApps:
		return m.State("dock.pinned") != metric.Pending && len(m.Rows("dock.pinned")) < 2
	case byKeys:
		return m.State("keys.shortcuts") != metric.Pending && len(rows.Shortcuts(m)) <= view.Searched
	case composeFirst:
		return !composes(m)
	case noCompose:
		return composes(m)
	case keepOpen:
		return !oneDisplay(m)
	case keepOpenOn:
		return oneDisplay(m)
	}
	return false
}

// composes is whether Caps Lock is the Compose key, by itself or with Shift. Until it is known, it is as Omarchy has it.
func composes(m machine.Machine) bool {
	does, known := m.Text("input.caps_lock")
	return !known || does == "omarchy"
}

// isMoot is whether a table can have no rows now, whatever there is. The button above it, which looks for them, says
// what to turn on first.
func isMoot(m machine.Machine, table string) bool {
	return table == "network.wifi_networks" && m.Off("network.wifi") ||
		table == "bluetooth.nearby" && m.Off("bluetooth.powered")
}

// Needless is whether a button has no use on this machine, so that a search leads to its page instead.
func Needless(m machine.Machine, action string) bool { return needless(m, action) }
