package search

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// RowMenu are the options of a menu that a row of a list has, such as the apps that the dock can pin or the resolutions of
// a display. The row is its place as a result has it: "list <table> <row key>". The menu is its pick, by its label, which
// may be empty when the row has only one. Ok is false when the row has no such menu.
func RowMenu(m machine.Machine, place, pick string) ([]metric.Option, bool) {
	parts := strings.SplitN(place, " ", 3)
	if len(parts) != 3 || parts[0] != "list" {
		return nil, false
	}
	home, ok := homeOf(parts[1])
	if !ok {
		return nil, false
	}
	it, ok := item(home.page, home.key)
	if !ok {
		return nil, false
	}
	for _, entry := range it.Entries(m) {
		if entry.Key == parts[2] {
			return pickOf(entry, pick)
		}
	}
	return nil, false
}

// pickOf is the options of the pick of a row that has this label, or the only pick when none is named.
func pickOf(entry view.Entry, label string) ([]metric.Option, bool) {
	for _, p := range entry.Picks {
		if p.Label == label || label == "" && len(entry.Picks) == 1 {
			return p.Options, true
		}
	}
	return nil, false
}
