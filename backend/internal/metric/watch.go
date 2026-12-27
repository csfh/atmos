package metric

import (
	"context"
	"sync"
	"time"
)

// slot is a metric being read. It is dropped with its last watcher, and its sampler's memory
// with it.
type slot struct {
	metric   Metric
	sample   sampler
	watchers map[*watcher]struct{}
	began    time.Time
	due      time.Time
	busy     bool
	last     Reading
	// failed is how many times in a row reading it went wrong. That there is no such thing isn't wrong.
	failed int
	// wrote is when it was last changed from here. A reading begun by then is out of date.
	wrote time.Time
	// For a metric that follows a path: when to look at it next, its time of change when last
	// looked at, and whether it was changing then.
	look    time.Time
	changed time.Time
	moving  bool
}

type watcher struct {
	deliver    func(Reading)
	background bool
}

// Watch calls deliver with what is known of each metric now, and again after every reading, until
// cancel. deliver runs under the engine's lock: it must return at once and not call the engine.
func (e *Engine) Watch(names []string, deliver func(Reading)) (cancel func(), err error) {
	return e.watch(names, &watcher{deliver: deliver})
}

func (e *Engine) watch(names []string, w *watcher) (cancel func(), err error) {
	e.mu.Lock()
	defer e.mu.Unlock()
	for _, name := range names {
		if _, ok := e.metrics[name]; !ok {
			return nil, unknownMetric(name)
		}
	}
	now := time.Now()
	for _, name := range names {
		s := e.slots[name]
		if s == nil {
			m := e.metrics[name]
			s = &slot{
				metric: m, sample: m.Read.start(), watchers: map[*watcher]struct{}{},
				last: Reading{Name: name, State: Pending},
			}
			e.slots[name] = s
		}
		if _, repeated := s.watchers[w]; repeated {
			continue
		}
		s.watchers[w] = struct{}{}
		w.deliver(s.last)
		// A window wants it sooner than the background did.
		if beat := s.interval(); beat > 0 {
			if sooner := nextDue(now, beat); sooner.Before(s.due) {
				s.due = sooner
			}
		}
	}
	e.wake()
	return func() {
		e.mu.Lock()
		defer e.mu.Unlock()
		for _, name := range names {
			if s := e.slots[name]; s != nil {
				delete(s.watchers, w)
				if len(s.watchers) == 0 {
					delete(e.slots, name)
				}
			}
		}
		e.wake() // for what nobody listens to any more
	}, nil
}

// Get returns one reading of each metric, waiting for those not read yet until ctx ends.
func (e *Engine) Get(ctx context.Context, names []string) ([]Reading, error) {
	var mu sync.Mutex
	got := map[string]Reading{}
	news := make(chan struct{}, 1)
	cancel, err := e.Watch(names, func(r Reading) {
		mu.Lock()
		got[r.Name] = r
		mu.Unlock()
		select {
		case news <- struct{}{}:
		default:
		}
	})
	if err != nil {
		return nil, err
	}
	defer cancel()
	for {
		mu.Lock()
		out, waiting := make([]Reading, 0, len(names)), false
		for _, name := range names {
			out = append(out, got[name])
			waiting = waiting || got[name].State == Pending
		}
		mu.Unlock()
		if !waiting {
			return out, nil
		}
		select {
		case <-news:
		case <-ctx.Done():
			return out, nil
		}
	}
}
