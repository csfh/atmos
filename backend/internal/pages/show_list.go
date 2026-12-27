package pages

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/rows"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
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
		out.Remark = remarked(m.Reading(table))
	}
	out.Rows = i.list.rows(m)
	rows.Finish(out.Rows)
	if len(i.list.Orders) > 0 {
		i.list.turn(out.Rows, turned(m)[i.metric()])
	}
	for _, e := range out.Rows {
		waiting(m, e.Buttons)
		waiting(m, e.Asides)
	}
}

// remarked is what a reading says about itself in place of a list, or nil if there is nothing to say.
func remarked(now metric.Reading) *view.Remark {
	says, brief := words.ListRemark(now)
	switch {
	case says == "":
		return nil
	case brief == "":
		return &view.Remark{Says: says}
	}
	return &view.Remark{Says: says, Why: words.Sentence(words.Why(now)), Brief: brief}
}

// waiting has the buttons say what to do first, that can only fail as things are now.
func waiting(m machine.Machine, buttons []view.Button) {
	for n, b := range buttons {
		if b.Does != nil && b.Does.Op == "actions.run" {
			buttons[n].Waits = actionWaits(m, b.Does.Name)
		}
	}
}
