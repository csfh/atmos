package metric

import (
	"errors"
	"testing"
	"time"
)

func TestShareAndRate(t *testing.T) {
	counters := []map[string]Counter{
		{"a": {10, 100}, "b": {50, 100}},
		{"a": {35, 200}, "b": {40, 200}, "new": {1, 2}},
		{"a": {35, 200}, "b": {40, 200}},
	}
	i := -1
	r := Share(func(*Host) (map[string]Counter, error) { i++; return counters[i], nil }).start()
	if _, err := r(NewHost("", time.Now())); !errors.Is(err, errPending) {
		t.Fatalf("the first sample gave %v", err)
	}
	got, err := r(NewHost("", time.Now()))
	// b went backwards, as idle time can: 0, not a negative share.
	if err != nil || len(got.values) != 2 || got.values["a"] != 25.0 || got.values["b"] != 0.0 {
		t.Fatalf("got %v, %v", got, err)
	}
	if got, err := r(NewHost("", time.Now())); err == nil {
		t.Fatalf("counters that stood still gave %v", got)
	}

	bytes := []map[string]float64{{"x": 1000, "reset": 900}, {"x": 5000, "reset": 3, "new": 7}}
	i = -1
	start := time.Now()
	r = Rate(func(*Host) (map[string]float64, error) { i++; return bytes[i], nil }).start()
	_, _ = r(NewHost("", start))
	got, err = r(NewHost("", start.Add(2*time.Second)))
	if err != nil || len(got.values) != 1 || got.values["x"] != 2000.0 {
		t.Fatalf("got %v, %v", got, err)
	}
}
