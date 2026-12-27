package metric

import (
	"testing"
	"time"
)

// A range needn't end on a step. What is rounded up stays within it.
func TestALevelIsRoundedWithinItsRange(t *testing.T) {
	m := Level{Name: "a.limit", Unit: Count, Min: 1, Max: 12, Step: 5, On: Every(time.Hour), Keep: NoHistory}.metric()
	m.Write = func(*Host, any) error { return nil }
	for given, want := range map[float64]float64{1: 1, 3: 1, 4: 6, 9: 11, 12: 11} {
		if got, err := m.accept(given); got != want || err != nil {
			t.Errorf("%v became %v: %v", given, got, err)
		}
	}
	m.Max = 9
	if got, err := m.accept(9.0); got != 9.0 || err != nil {
		t.Errorf("the highest became %v: %v", got, err)
	}
}
