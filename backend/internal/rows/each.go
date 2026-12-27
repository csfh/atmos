package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// each has an entry for every row of a table.
func each(m machine.Machine, table string, entry func(metric.Row) view.Entry) []view.Entry {
	var all []view.Entry
	for _, r := range m.Rows(table) {
		all = append(all, entry(r))
	}
	return all
}
