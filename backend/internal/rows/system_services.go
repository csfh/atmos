package rows

import (
	"cmp"
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// SystemServices are the services of the machine, in order of what needs looking at first.
func SystemServices(m machine.Machine) []view.Entry {
	return inOrder(false, m.Rows("services.system"))
}

// inOrder is the rows of services, with what failed first, and then what runs. Their other order is that of the names
// alone.
func inOrder(user bool, rows []metric.Row) []view.Entry {
	rows = slices.Clone(rows)
	slices.SortStableFunc(rows, func(a, b metric.Row) int {
		return strings.Compare(strings.ToLower(a.Text("title")), strings.ToLower(b.Text("title")))
	})
	place := make([]int, len(rows))
	for i := range place {
		place[i] = i
	}
	slices.SortStableFunc(place, func(a, b int) int {
		return cmp.Compare(rank(rows[a]), rank(rows[b]))
	})
	var all []view.Entry
	for _, i := range place {
		e := service(user, rows[i])
		e.Weight = -float64(i)
		all = append(all, e)
	}
	return all
}

// rank is where a service goes: failed ones first, then running ones.
func rank(r metric.Row) int {
	n := 0
	if !r.Flag("failed") {
		n += 2
	}
	if !r.Flag("running") {
		n++
	}
	return n
}
