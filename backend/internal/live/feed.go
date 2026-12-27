package live

import (
	"context"
	"maps"
	"sync"
	"time"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
)

// settle is how long to wait for more after something has changed: many readings come at once.
const settle = 25 * time.Millisecond

// feed has the last readings of some metrics, and calls tell when there are others.
type feed struct {
	tell func()
	stop func()
	// changed has something in it when there is something new to tell.
	changed chan struct{}

	mu   sync.Mutex // for the readings, which come while the engine is locked
	home string
	read map[string]metric.Reading
}

// follow begins once what is known was told. Paths are written from this home.
func follow(engine *metric.Engine, names []string, home string, tell func()) (*feed, error) {
	f := &feed{tell: tell, changed: make(chan struct{}, 1), home: home, read: map[string]metric.Reading{}}
	unwatch, err := engine.Watch(names, f.note)
	if err != nil {
		return nil, err
	}
	ctx, cancel := context.WithCancel(context.Background())
	f.stop = func() { cancel(); unwatch() }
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
			f.tell()
		}
		select {
		case <-ctx.Done():
			return
		case <-time.After(settle):
		}
	}
}
