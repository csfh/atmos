package pages

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
)

// list_ is a list of a page.
type list_ struct {
	rows func(machine.Machine) []view.Entry
	// name is what one goes by that no table is for.
	name string
	view.Listed
}

// table is what a list goes by.
func (l *list_) table(metrics []string) string {
	if l.name != "" {
		return l.name
	}
	return metrics[0]
}

// list shows a table with what else its rows need. None is said when there are no rows.
func list(rows func(machine.Machine) []view.Entry, none string, metrics ...string) Item {
	return Item{kind: view.List, metrics: metrics, list: &list_{rows: rows, Listed: view.Listed{None: none}}}
}

// fixedList shows rows that are the same on every machine, and in no table. It goes by a name of its own.
func fixedList(name string, rows func(machine.Machine) []view.Entry) Item {
	return Item{kind: view.List, list: &list_{name: name, rows: rows}}
}

// along is for one that the search of the list of this table looks through, too.
func (i Item) along(table string) Item { i.list.Along = listKey(table); return i }

// find is for one that can be long, and gets a field to search it.
func (i Item) find(what string) Item { i.list.Find = what; return i }

// holds is what only this one has, where its search looks through another, too: "Show all 219 desktop shortcuts" counts
// other rows than that does.
func (i Item) holds(what string) Item { i.list.Holds = what; return i }

// filled is how something comes to be in it, for a list that a page is there for. Without rows that takes the place of
// the whole card.
func (i Item) filled(how string) Item { i.list.Filled = how; return i }

// well is for one that is good news when it is empty.
func (i Item) well() Item { i.list.Well = true; return i }

// orders are what its rows are in the order of, and what else they can be.
func (i Item) orders(names ...string) Item { i.list.Orders = names; return i }

// long is for one that has thousands, always in the order of their names.
func (i Item) long() Item { i.list.Long = true; return i }

// restless is for one whose rows change places every few seconds.
func (i Item) restless() Item { i.list.Restless = true; return i }

// cards is for one whose rows have settings of their own, each the same.
func (i Item) cards() Item { i.list.Cards = true; return i }

// switches says what the rows are, and what their switches do.
func (i Item) switches(rows, what string) Item {
	i.list.Heads = &view.Heads{Rows: rows, Switches: what}
	return i
}

// values says what the rows are, and what their value is, where it doesn't say so by itself.
func (i Item) values(rows, value string) Item {
	i.list.Heads = &view.Heads{Rows: rows, Value: value}
	return i
}

// amounts says what the rows are, and what their value and their amount are.
func (i Item) amounts(rows, value, amount string) Item {
	i.list.Heads = &view.Heads{Rows: rows, Value: value, Amount: amount}
	return i
}

// valuesAndSwitches says what the rows are, what their value is, and what their switches do.
func (i Item) valuesAndSwitches(rows, value, what string) Item {
	i.list.Heads = &view.Heads{Rows: rows, Value: value, Switches: what}
	return i
}

// Searchable is whether a list has a search field of its own, once it is long.
func (i Item) Searchable() bool { return i.list != nil && i.list.Find != "" }

// Along is the key of the list whose search looks through this one, too, or nothing.
func (i Item) Along() string {
	if i.list == nil {
		return ""
	}
	return i.list.Along
}

// Entries are the rows of a list as they are now, or none for an item that is not a list.
func (i Item) Entries(m machine.Machine) []view.Entry {
	if i.list == nil {
		return nil
	}
	return i.list.rows(m)
}
