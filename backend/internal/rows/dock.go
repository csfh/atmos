package rows

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// pinned are the apps that are always in the dock, in its order.
func pinned(m machine.Machine) []string {
	var ids []string
	for _, r := range m.Rows("dock.pinned") {
		ids = append(ids, r.Text("id"))
	}
	return ids
}

// pinAside is the menu of an app that puts it in the dock, or takes it out again. There is no such offer where
// there is no dock to put it in.
func pinAside(m machine.Machine, id string) (view.Button, bool) {
	if state := m.State("dock.pinned"); state != metric.OK && state != metric.Stale {
		return view.Button{}, false
	}
	if slices.Contains(pinned(m), id) {
		return press("Remove from the dock", view.Run("dock.unpin", view.Args{"id": id}, id)), true
	}
	return press("Add to the dock", view.Run("dock.pin", view.Args{"id": id}, id)), true
}
