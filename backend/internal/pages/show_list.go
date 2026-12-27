package pages

import (
	"github.com/csfh/atmos/backend/internal/words"
	"slices"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/rows"
	"github.com/csfh/atmos/backend/internal/view"
)

func (i Item) showList(m machine.Machine, out *view.Item) {
	listed := i.list.Listed
	out.List = &listed
	// With only some of what it is made of it would say one thing first, and another right after.
	pending := func(name string) bool { return m.State(name) == metric.Pending }
	if slices.ContainsFunc(i.metrics, pending) {
		out.Reading = true
		return
	}
	if table := i.metric(); table != "" {
		out.Remark = words.ListRemark(m.Reading(table))
	}
	out.Rows = i.list.rows(m)
	rows.Finish(out.Rows)
	for _, e := range out.Rows {
		waiting(m, e.Buttons)
		waiting(m, e.Asides)
	}
}

// waiting has the buttons say what to do first, that can only fail as things are now.
func waiting(m machine.Machine, buttons []view.Button) {
	for n, b := range buttons {
		if b.Does != nil && b.Does.Op == "actions.run" {
			buttons[n].Waits = actionWaits(m, b.Does.Name)
		}
	}
}
