package pages

import (
	"cmp"
	"slices"
	"strconv"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
)

// turnedLists is the setting that says which lists are in another of their orders than the usual one.
const turnedLists = "atmos.list_orders"

// turned are the lists that are in another order, by their tables, each with the place of that.
func turned(m machine.Machine) map[string]int {
	var out map[string]int
	all, _ := m.Text(turnedLists)
	for order := range strings.SplitSeq(all, ", ") {
		table, at, _ := strings.Cut(order, " ")
		if by, err := strconv.Atoi(at); err == nil {
			if out == nil {
				out = map[string]int{}
			}
			out[table] = by
		}
	}
	return out
}

// turn puts the rows in one of the orders of their list, once there are enough of them for that to be offered. They
// come in the first.
func (l *list_) turn(all []view.Entry, order int) {
	if len(all) <= view.Searched || order <= 0 || order >= len(l.Orders) {
		return
	}
	if l.Heads != nil && l.Orders[order] == l.Heads.Switches {
		slices.SortStableFunc(all, func(a, b view.Entry) int { return cmp.Compare(bySwitch(a), bySwitch(b)) })
		return
	}
	slices.SortStableFunc(all, func(a, b view.Entry) int { return cmp.Compare(b.Weight, a.Weight) })
}

// bySwitch has what is on before what is off, and last what can't be either.
func bySwitch(e view.Entry) int {
	switch {
	case e.Switch == nil:
		return 2
	case !e.Switch.On:
		return 1
	}
	return 0
}
