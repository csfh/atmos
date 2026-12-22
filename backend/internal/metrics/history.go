package metrics

import . "github.com/csfh/atmos/backend/internal/metric"

func init() {
	Register(Toggle{
		Name: "history.collecting",
		On:   Collecting,
		Read: (*Host).Collecting,
		Keep: NoHistory,
	})
}
