package drawings

import (
	"math"
	"testing"

	"github.com/csfh/atmos/backend/internal/machine"
)

// However old the oldest samples are, down to exactly as old as the line is long.
func TestARecentLineStaysInItsPlace(t *testing.T) {
	for shift := 500.0; shift <= 10_000; shift += 500 {
		var samples []machine.Sample
		for i := range 15 {
			samples = append(samples, machine.Sample{float64(i) * 10_000, float64(i * 7 % 40)})
		}
		line := trail(append(samples, machine.Sample{140_000 + shift, 20}))
		for i, at := range line {
			if min(at[0], at[1]) < 0 || max(at[0], at[1]) > 1 || i > 0 && at[0] >= line[i-1][0] {
				t.Errorf("%v: %v", shift, line)
			}
		}
		if line[0][0] != 1 || line[len(line)-1][0] != 0 {
			t.Errorf("%v: it goes from %v to %v", shift, line[len(line)-1], line[0])
		}
	}
}

// What was read each second is as calm as what was read every ten before.
func TestARecentLineIsAsSmoothAtItsEnd(t *testing.T) {
	var samples []machine.Sample
	for i := range 6 {
		samples = append(samples, machine.Sample{float64(i)*recentStep + 5000, 30})
	}
	// It goes up and down all the time, by 30 on average.
	for i := 60; i < 95; i++ {
		samples = append(samples, machine.Sample{float64(i) * 1000, []float64{5, 55}[i%2]})
	}
	points := evened(samples)
	if len(points) != 6+3+1 || points[9][0] != 94_000 {
		t.Fatalf("it has the points %v", points)
	}
	for i, p := range points {
		if math.Abs(p[1]-30) >= 0.1 || i > 0 && p[0] <= points[i-1][0] {
			t.Errorf("point %d is %v", i, p)
		}
	}
	// Only the end moves while a step goes on.
	more := evened(append(samples, machine.Sample{95_000, 90}))
	for i, p := range points[:9] {
		if more[i] != p {
			t.Errorf("point %d went from %v to %v", i, p, more[i])
		}
	}
	if evened(nil) != nil || len(recently("", []machine.Sample{{7, 4}}).Line) != 0 {
		t.Error("there is a line where there is nothing to draw")
	}
}
