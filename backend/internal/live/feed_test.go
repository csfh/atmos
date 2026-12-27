package live

import (
	"fmt"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Readings come at any moment, also while somebody opens a page: neither may wait for the other.
func TestOpeningGoesOnWhileReadingsCome(t *testing.T) {
	var all []metric.Metric
	var names []string
	for i := range 40 {
		name := fmt.Sprintf("a.b%d", i)
		names = append(names, name)
		all = append(all, metric.Metric{
			Name: name, Kind: metric.KindTimeseries, Unit: metric.Count, When: metric.Every(time.Millisecond), Keep: metric.LatestOnly(),
			Read: metric.Each(func(*metric.Host) (map[string]float64, error) { return map[string]float64{"": 1}, nil }),
		})
	}
	engine := metric.NewEngine(all, t.TempDir(), nil)
	go engine.Run(t.Context())
	done := make(chan struct{})
	go func() {
		defer close(done)
		for range 4000 {
			feed, err := follow(engine, names, "", func() {})
			if err != nil {
				t.Error(err)
				return
			}
			feed.stop()
		}
	}()
	select {
	case <-done:
	case <-time.After(20 * time.Second):
		t.Fatal("both wait for each other")
	}
}
