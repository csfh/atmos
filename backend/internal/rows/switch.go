package rows

import "github.com/csfh/atmos/backend/internal/view"

// flips is a switch, with what turns it on or off.
func flips(label string, on bool, turn func(on bool) view.Call) *view.Switch {
	return &view.Switch{Label: label, On: on, Turns: turn(!on), Back: turn(on)}
}

// locked is a switch that can't be flipped yet, with what to do first.
func locked(label, first string) *view.Switch { return &view.Switch{Label: label, Waits: first} }
