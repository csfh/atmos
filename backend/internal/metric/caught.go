package metric

import (
	"context"
	"time"
)

// glimpse is how often CatchUp looks whether the readings are there.
const glimpse = 5 * time.Millisecond

// CatchUp waits until all of these that are due have been read, or until ctx ends. Whoever has just changed something
// can say how it is then.
func (e *Engine) CatchUp(ctx context.Context, names []string) {
	for e.behind(names) {
		select {
		case <-ctx.Done():
			return
		case <-time.After(glimpse):
		}
	}
}

// behind is whether any of these is due or being read. One that is measured over time always is, sooner or later, and
// no change is seen in it at once.
func (e *Engine) behind(names []string) bool {
	now := time.Now()
	e.mu.Lock()
	defer e.mu.Unlock()
	for _, name := range names {
		s := e.slots[name]
		if s != nil && s.metric.Kind != KindTimeseries && (s.busy || !s.due.After(now)) {
			return true
		}
	}
	return false
}
