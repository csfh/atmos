package live

import (
	"context"
	"maps"
	"sync"
	"time"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
)

const (
	// settle is how long to wait for more after something has changed: many readings come at once.
	settle = 25 * time.Millisecond
	// ages is how often to look when nothing has: some of it says how long ago something was.
	ages = 30 * time.Second
)

// feed has the last readings of some metrics, and calls tell when there are others.
type feed struct {
	engine *metric.Engine
	names  []string
	tell   func()
	stop   func()
	// open ends when it is stopped.
	open context.Context
	// changed has something in it when there is something new to tell.
	changed chan struct{}

	mu   sync.Mutex // for the readings, which come while the engine is locked
	home string
	read map[string]metric.Reading
}

// follow begins once what is known was told. Paths are written from this home.
func follow(engine *metric.Engine, names []string, home string, tell func()) (*feed, error) {
	f := &feed{engine: engine, names: names, tell: tell, changed: make(chan struct{}, 1), home: home, read: map[string]metric.Reading{}}
	unwatch, err := engine.Watch(names, f.note)
	if err != nil {
		return nil, err
	}
	for _, name := range names {
		if last, ok := engine.Last(name); ok {
			f.recall(last)
		}
	}
	ctx, cancel := context.WithCancel(context.Background())
	f.open, f.stop = ctx, func() { cancel(); unwatch() }
	go f.run(ctx)
	return f, nil
}

func (f *feed) note(r metric.Reading) {
	f.mu.Lock()
	f.read[r.Name] = r
	f.mu.Unlock()
	select {
	case f.changed <- struct{}{}:
	default:
	}
}

// recall has what was read long ago, which is better than nothing while it is read again. The engine isn't asked for it
// in here: it may be waiting to note something.
func (f *feed) recall(last metric.Reading) {
	f.mu.Lock()
	defer f.mu.Unlock()
	if f.read[last.Name].State == metric.Pending {
		f.read[last.Name] = last
	}
}

// CatchUp waits until what has just been changed is read, or until ctx ends, and tells of it.
func (f *feed) CatchUp(ctx context.Context) {
	f.engine.CatchUp(ctx, f.names)
	f.tell()
}

func (f *feed) machine() machine.Machine {
	f.mu.Lock()
	defer f.mu.Unlock()
	return machine.Machine{Home: f.home, Readings: maps.Clone(f.read)}
}

func (f *feed) run(ctx context.Context) {
	for {
		select {
		case <-ctx.Done():
			return
		case <-f.changed:
		case <-time.After(ages):
		}
		f.tell()
		select {
		case <-ctx.Done():
			return
		case <-time.After(settle):
		}
	}
}
