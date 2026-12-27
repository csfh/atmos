package metric

import (
	"errors"
	"time"
)

// Values holds a metric's values by key, such as a thread number. A metric with a single value
// uses the key "". Each is a float64, bool or string, as its kind says.
type Values map[string]any

// Counter is a part of a growing total, such as busy time out of all time.
type Counter struct{ Part, Total float64 }

// sample is what one reading gives: values, or rows for a Table. A Choice that finds its options
// gives those too.
type sample struct {
	values  Values
	rows    []Row
	options []Option
}

type sampler func(*Host) (sample, error)

type way int

const (
	plain way = iota
	rate
	share
)

// Reader wraps a Timeseries' callback. Make one with One, Each, Rate or Share.
//
// The callback only reads. What Rate and Share remember between readings is made afresh by start, each time a metric
// begins to be read, so a value never spans a time nobody looked. It does span a reading that failed.
type Reader struct {
	way   way
	start func() sampler
}

// errPending says a reading needs one more sample before it has a value.
var errPending = errors.New("waiting for a second sample")

// One reads a single value.
func One(read func(*Host) (float64, error)) Reader { return single(read) }

func single[T float64 | bool | string](read func(*Host) (T, error)) Reader {
	if read == nil {
		return Reader{}
	}
	return Reader{start: func() sampler {
		return func(h *Host) (sample, error) {
			v, err := read(h)
			return sample{values: Values{"": v}}, err
		}
	}}
}

func choosing(c Choice) Reader {
	if c.Find == nil || c.Read == nil {
		return single(c.Read)
	}
	return Reader{start: func() sampler {
		return func(h *Host) (sample, error) {
			options, err := c.Find(h)
			if err != nil {
				return sample{}, err
			}
			v, err := c.Read(h)
			return sample{values: Values{"": v}, options: options}, err
		}
	}}
}

func tabled(read func(*Host) ([]Row, error)) Reader {
	if read == nil {
		return Reader{}
	}
	return Reader{start: func() sampler {
		return func(h *Host) (sample, error) {
			rows, err := read(h)
			return sample{rows: append([]Row{}, rows...)}, err
		}
	}}
}

// Each reads one value per item, such as a temperature per sensor.
func Each(read func(*Host) (map[string]float64, error)) Reader {
	return Reader{start: func() sampler {
		return func(h *Host) (sample, error) {
			found, err := read(h)
			out := Values{}
			for key, v := range found {
				out[key] = v
			}
			return sample{values: out}, err
		}
	}}
}

// Rate reads counters that only grow and reports how fast each does, per second.
func Rate(read func(*Host) (map[string]float64, error)) Reader {
	return Reader{way: rate, start: func() sampler {
		var before map[string]float64
		var at time.Time
		return func(h *Host) (sample, error) {
			now, err := read(h)
			if err != nil {
				return sample{}, err
			}
			was, seconds := before, h.Now.Sub(at).Seconds()
			before, at = now, h.Now
			if was == nil {
				return sample{}, errPending
			}
			if seconds <= 0 {
				return sample{}, errors.New("the clock did not advance")
			}
			out := Values{}
			for key, v := range now {
				// A new item has nothing to compare with, and a counter that fell was reset.
				if old, ok := was[key]; ok && v >= old {
					out[key] = (v - old) / seconds
				}
			}
			return sample{values: out}, nil
		}
	}}
}

// Share reads pairs of counters and reports how much of each total's growth was the part, in
// percent.
func Share(read func(*Host) (map[string]Counter, error)) Reader {
	return Reader{way: share, start: func() sampler {
		var before map[string]Counter
		return func(h *Host) (sample, error) {
			now, err := read(h)
			if err != nil {
				return sample{}, err
			}
			was := before
			before = now
			if was == nil {
				return sample{}, errPending
			}
			out := Values{}
			for key, c := range now {
				if old, ok := was[key]; ok && c.Total > old.Total {
					// Linux lets idle time step back a little, which would leave 0 to 100.
					out[key] = min(max(100*(c.Part-old.Part)/(c.Total-old.Total), 0), 100)
				}
			}
			if len(out) == 0 && len(now) > 0 {
				return sample{}, errors.New("the counters did not advance")
			}
			return sample{values: out}, nil
		}
	}}
}

// Replay reads the given rounds in order and returns the last result, for testing definitions
// against fixtures.
func (m Metric) Replay(rounds ...*Host) (Reading, error) {
	read := m.Read.start()
	last := Reading{Name: m.Name, State: Pending}
	for _, h := range rounds {
		s, err := read(h)
		if err == nil {
			err = m.verify(s)
		}
		if errors.Is(err, errPending) {
			continue
		}
		last = after(last, h.Now, outcome{s, err})
		if err != nil {
			return last, err
		}
	}
	return last, nil
}
