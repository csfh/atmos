package pages

import (
	"cmp"
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// trials are the changes that are undone unless somebody keeps them, the one with the least time left first, and of two
// with as much the older.
func trials(m machine.Machine) []view.Trial {
	out := []view.Trial{}
	for _, r := range m.Rows("atmos.changes") {
		if r.Number("until") > 0 {
			out = append(out, trial(m, r))
		}
	}
	slices.Reverse(out)
	slices.SortStableFunc(out, func(a, b view.Trial) int { return cmp.Compare(a.Until, b.Until) })
	return out
}

func trial(m machine.Machine, r metric.Row) view.Trial {
	told, id := Tell(m, r), r.Text("id")
	out := view.Trial{
		ID: id, Asks: "Keep the new " + strings.ToLower(told.What) + "?", Heard: told.Spoken(), Until: r.Number("until"),
		Made: view.Place{Page: told.Page, Key: madeWith(r), Setting: r.Text("what")}, Keep: over("changes.keep", id), Undo: over("changes.undo", id),
	}
	detail, _ := told.Went()
	out.Change, out.Name = detail.String(), cmp.Or(out.Heard, told.What)
	switch {
	case r.Text("name") == "input.left_handed":
		out.Asks = "Keep the mouse buttons like this?"
	case r.Text("name") == "film.direct_scanout":
		out.Asks = "Keep the new way to fill the screen?"
	case setsControl(r.Text("name")): // of which its change says what it is
		out.Asks = "Keep the new display setting?"
		out.Change = view.Details(told.What, out.Change).String()
		out.Heard = view.Details(told.What, out.Heard).String()
	}
	return out
}

// over is something to do with the change of this id.
func over(op, id string) view.Call { return view.Call{Op: op, Name: id, Key: op + " " + id} }

// setsControl is whether an action sets one of the controls that a device has, by its id.
func setsControl(name string) bool {
	at := slices.IndexFunc(metric.Actions(), func(a metric.Action) bool { return a.Name == name })
	if at < 0 {
		return false
	}
	takes := metric.Actions()[at].Takes
	return len(takes) == 2 && takes[0].Name == "id" && takes[1].Name == "to"
}

// madeWith is what a change was made with: a setting, or an action and what it was for, as in the key of a call.
func madeWith(r metric.Row) string {
	return strings.TrimSpace(r.Text("name") + " " + r.Text("item"))
}
