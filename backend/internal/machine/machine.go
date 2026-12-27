// Package machine is what is known of a machine at one moment: the last reading of each metric.
package machine

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Machine answers from the readings that it was given. Of what isn't among them nothing is known yet.
type Machine struct {
	// Home is the folder that paths are written from with a tilde.
	Home     string
	Readings map[string]metric.Reading
	// Recent are the last minutes of what is drawn as it goes, by metric.
	Recent map[string][]Sample
	// Missed is told the name of a metric that has no reading, for a test to find one that doesn't exist.
	Missed func(name string)
}

// Reading is the last one of a metric. It is pending before the first.
func (m Machine) Reading(name string) metric.Reading {
	if r, ok := m.Readings[name]; ok {
		return r
	}
	if m.Missed != nil {
		m.Missed(name)
	}
	return metric.Reading{Name: name, State: metric.Pending}
}

// State is how the last reading of a metric went.
func (m Machine) State(name string) metric.State { return m.Reading(name).State }

// Value is that of a metric that has only one, or nil while there is none.
func (m Machine) Value(name string) any { return m.Reading(name).Values[""] }

// Is is whether a metric is known to have this value.
func (m Machine) Is(name string, values ...any) bool {
	v := m.Value(name)
	return v != nil && slices.Contains(values, v)
}

// On and Off are whether a toggle is known to be that.
func (m Machine) On(name string) bool  { return m.Is(name, true) }
func (m Machine) Off(name string) bool { return m.Is(name, false) }

// Text is that of a metric, and whether it is known.
func (m Machine) Text(name string) (string, bool) { v, ok := m.Value(name).(string); return v, ok }

// Number is that of a metric, and whether it is known.
func (m Machine) Number(name string) (float64, bool) { v, ok := m.Value(name).(float64); return v, ok }

// Rows are those of a table. An old list will do, or all would move when it can't be read once.
func (m Machine) Rows(name string) []metric.Row { return m.Reading(name).Rows }

// Read is whether a metric was read at all, now or before.
func (m Machine) Read(name string) bool {
	state := m.State(name)
	return state == metric.OK || state == metric.Stale
}

// Lacks is whether this machine doesn't have a metric because this thing isn't there.
func (m Machine) Lacks(name, thing string) bool { return m.Reading(name).Lacks == thing }
