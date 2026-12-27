package pages

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

func (i Item) showButton(m machine.Machine, out *view.Item) {
	b := i.run
	if other, hint := instead(m, b.action); other != nil {
		out.Buttons, out.Hint = []view.Button{*other}, hint
		return
	}
	button := b.button()
	button.Waits = actionWaits(m, b.action)
	out.Hint = first(button.Waits, i.hint)
	if b.menu != nil {
		pick := &view.Pick{Label: b.says, Does: b.call(), Into: b.menu.argument, File: b.file}
		for _, value := range b.menu.values {
			pick.Options = append(pick.Options, metric.Option{Value: value, Label: b.menu.called(value)})
		}
		out.Pick = pick
	} else {
		out.Buttons = []view.Button{button}
	}
	if b.count == nil {
		return
	}
	// How much there is is still to come, and the button is there already.
	out.Reading = m.State(b.count.table) == metric.Pending
	if m.Read(b.count.table) {
		count := len(m.Rows(b.count.table))
		out.Count = b.count.says(count)
		if place, _, ok := home(b.count.table); ok && count > 0 {
			out.Leads = &place
		}
	}
}
