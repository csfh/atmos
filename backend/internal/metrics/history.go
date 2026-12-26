package metrics

import . "github.com/csfh/atmos/backend/internal/metric"

func init() {
	Register(Toggle{
		Name: "history.collecting", On: Collecting, Keep: NoHistory,
		Read:  (*Host).Collecting,
		Write: (*Host).Collect,
	})
}
