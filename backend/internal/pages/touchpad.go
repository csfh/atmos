package pages

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
)

const touchpad = "touchpad"

// ofTouchpads are the settings that are there all the same on a machine without one.
var ofTouchpads = []string{
	"input.touchpad_natural_scroll", "input.tap_to_click", "input.disable_while_typing",
	"input.touchpad_scroll_factor", "workspaces.swipe",
}

// lacksTouchpad is whether a setting is of a touchpad that this machine is known not to have. An old list will do, or
// all would move when it can't be read once.
func lacksTouchpad(m machine.Machine, setting string) bool {
	return slices.Contains(ofTouchpads, setting) && m.Read("input.devices") &&
		!slices.ContainsFunc(m.Rows("input.devices"), func(r metric.Row) bool { return r.Text("kind") == "Touchpad" })
}
