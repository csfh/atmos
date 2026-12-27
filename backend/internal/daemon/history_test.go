package daemon

import (
	"fmt"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestHistoryIsServed(t *testing.T) {
	m := metric.Metric{Name: "a.b", Kind: metric.KindTimeseries, Unit: metric.Count, When: metric.Every(5 * time.Millisecond),
		Keep: metric.Record(20*time.Millisecond, time.Hour), Read: metric.One(func(*metric.Host) (float64, error) { return 7, nil })}
	store, err := metric.OpenStore(t.TempDir(), []metric.Metric{m})
	if err != nil {
		t.Fatal(err)
	}
	d := &Daemon{Store: store}
	// start fills in its own metric of the same name.
	socket, reads, _ := start(t, d, 0)
	c := dial(t, socket)
	if reads.Load() != 0 {
		t.Error("read a metric without a history in the background")
	}
	ask := fmt.Sprintf(`{"op":"metrics.history","names":["a.b"],"since":%d}`, time.Now().Add(-time.Hour).UnixMilli())
	history := c.reply(t, ask)["result"].(map[string]any)["history"].(map[string]any)
	if history["name"] != "a.b" || history["points"] == nil {
		t.Errorf("history gave %v", history)
	}
}
