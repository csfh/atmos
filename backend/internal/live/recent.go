package live

import (
	"slices"
	"time"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
)

const (
	// lately is how far back the recent samples go, and apart what two of them are at most to belong together. One is
	// recorded every ten seconds while nobody watches.
	lately = 2 * time.Minute
	apart  = 30 * time.Second
	step   = 10 * time.Second
)

// recent are the last minutes of a metric: those that were recorded before anybody watched, and then every reading.
type recent struct {
	name    string
	store   *metric.Store
	samples []machine.Sample
}

// with adds a reading, unless it is there already, and returns them all.
func (r *recent) with(now metric.Reading) []machine.Sample {
	value, ok := now.Values[""].(float64)
	last := r.last()
	if !ok || last != 0 && now.At <= last {
		return r.samples
	}
	if now.At-last > apart.Milliseconds() {
		r.samples = r.recorded(now.At)
	}
	r.samples = append(r.samples, machine.Sample{float64(now.At), value})
	// The last one that is too old says where the line comes from.
	begins := now.At - lately.Milliseconds()
	old := 0
	for i, sample := range r.samples {
		if int64(sample[0]) < begins {
			old = i
		}
	}
	// What was sent is not to change.
	r.samples = slices.Clone(r.samples[old:])
	return r.samples
}

func (r *recent) last() int64 {
	if len(r.samples) == 0 {
		return 0
	}
	return int64(r.samples[len(r.samples)-1][0])
}

// recorded are those that lead up to this moment without a gap.
func (r *recent) recorded(until int64) []machine.Sample {
	to := time.UnixMilli(until)
	had, err := r.store.History(r.name, to.Add(-lately-2*step), to, int((lately+2*step)/step))
	if err != nil {
		return nil
	}
	var out []machine.Sample
	for _, point := range had.Points[""] {
		at := int64(point[0]) + had.StepMs/2
		if n := len(out); n > 0 && at-int64(out[n-1][0]) > apart.Milliseconds() {
			out = nil
		}
		if at < until {
			out = append(out, machine.Sample{float64(at), point[1]})
		}
	}
	if n := len(out); n > 0 && until-int64(out[n-1][0]) > apart.Milliseconds() {
		return nil
	}
	return out
}
