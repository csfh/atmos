package live

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
)

func usage(at int64, share float64) metric.Reading {
	return metric.Reading{Name: "cpu.usage", State: metric.OK, At: at, Values: metric.Values{"": share}}
}

func TestTheRecentSamplesAreThoseOfTheLastMinutes(t *testing.T) {
	const second = 1000
	// Without a history it begins with the first reading.
	r := recent{name: "cpu.usage"}
	begin := int64(1_800_000_000_000)
	if got := r.with(usage(begin, 5)); len(got) != 1 || got[0][1] != 5 {
		t.Fatalf("after the first reading there are %v", got)
	}
	if got := r.with(usage(begin, 5)); len(got) != 1 {
		t.Errorf("the same reading counts twice: %v", got)
	}
	for i := int64(1); i <= 100; i++ {
		r.with(usage(begin+i*2*second, float64(i)))
	}
	last := begin + 200*second
	// One more than that says where the line comes from.
	if from := int64(r.samples[0][0]); last-from <= lately.Milliseconds() || last-from > lately.Milliseconds()+2*second {
		t.Errorf("they go back %d ms", last-from)
	}
	// What is long after them doesn't belong to them.
	if got := r.with(usage(last+60*second, 7)); len(got) != 1 {
		t.Errorf("after a gap there are %d", len(got))
	}
}
