package metric

import (
	"testing"
	"time"
)

var (
	series1 = Timeseries{Name: "a.load", Unit: Count, Every: time.Second, Read: one(1),
		Keep: Record(10*time.Second, 24*time.Hour).ThenAverage(5*time.Minute, 30*24*time.Hour)}.metric()
	toggle1 = Toggle{Name: "a.on", On: Every(time.Second), Keep: 3, Read: func(*Host) (bool, error) { return true, nil }}.metric()
)

func open(t *testing.T, dir string, all ...Metric) *Store {
	t.Helper()
	s, err := OpenStore(dir, all)
	if err != nil {
		t.Fatal(err)
	}
	return s
}

func must(t *testing.T, err error) {
	t.Helper()
	if err != nil {
		t.Fatal(err)
	}
}

func reading(m Metric, at time.Time, v any) Reading {
	return Reading{Name: m.Name, State: OK, At: at.UnixMilli(), Values: Values{"": v}}
}
