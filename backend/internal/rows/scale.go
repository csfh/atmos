package rows

import (
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// scale is that of the setting with this name, for a slider that sets the same of one thing.
func scale(name string) view.Scale {
	m, _ := metric.Named(name)
	return view.ScaleOf(m)
}
