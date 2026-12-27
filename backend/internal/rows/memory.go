package rows

import (
	"fmt"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// slots is as many modules as a desktop has slots for, where it matters which is in which.
const slots = 4

// Memory are the memory modules. More than anyone could put in are one row if they are all alike.
func Memory(m machine.Machine) []view.Entry {
	all := m.Rows("hardware.memory")
	if len(all) > slots && alike(all) {
		total := 0.0
		for _, r := range all {
			total += r.Number("size")
		}
		title := fmt.Sprintf("%d modules of %s", len(all), words.Whole(words.InMemory(all[0].Number("size"))))
		return []view.Entry{{
			Key: "alike", Title: title, Detail: moduleAbout(all[0]), Value: words.Whole(words.InMemory(total)),
		}}
	}
	return each(m, "hardware.memory", func(r metric.Row) view.Entry {
		return view.Entry{
			Key: r.Text("slot"), Title: r.Text("slot"), Detail: moduleAbout(r),
			Value: words.Whole(words.InMemory(r.Number("size"))),
		}
	})
}

// alike is whether all modules are the same, in size and in what they are.
func alike(all []metric.Row) bool {
	for _, r := range all {
		if r.Number("size") != all[0].Number("size") || moduleAbout(r).String() != moduleAbout(all[0]).String() {
			return false
		}
	}
	return true
}

// moduleAbout is who made a module and what it is.
func moduleAbout(r metric.Row) view.Detail {
	return view.Details(r.Text("maker"), r.Text("kind"), r.Text("speed"))
}
