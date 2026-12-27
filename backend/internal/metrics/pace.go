package metrics

import (
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// polled is for what doesn't say when it changes and is cheap to ask.
const polled = 2 * time.Second

// day keeps a day in fine steps and a month in coarse ones.
func day() Keep {
	return Record(10*time.Second, 24*time.Hour).ThenAverage(5*time.Minute, 30*24*time.Hour)
}
