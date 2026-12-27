package metric

import (
	"strings"
	"time"
)

// unsettle has what an action takes apart for a moment stay as it was read last, until the action is over: while sound
// is started again there are no speakers, and saying so would only be true for a second.
func (e *Engine) unsettle(a Action) (settled func()) {
	if a.Unsettles == "" {
		return func() {}
	}
	e.mu.Lock()
	defer e.mu.Unlock()
	e.unsettled = append(e.unsettled, a.Unsettles)
	return func() {
		e.mu.Lock()
		defer e.mu.Unlock()
		for i, prefix := range e.unsettled {
			if prefix == a.Unsettles {
				e.unsettled = append(e.unsettled[:i:i], e.unsettled[i+1:]...)
				break
			}
		}
		for name, s := range e.slots {
			if strings.HasPrefix(name, a.Unsettles) {
				s.wrote = time.Now() // what is being read just now is from before
			}
		}
	}
}

// isUnsettled is whether a metric that was read before is taken apart now. It runs under the engine's lock.
func (e *Engine) isUnsettled(s *slot) bool {
	if s.last.State == Pending {
		return false
	}
	for _, prefix := range e.unsettled {
		if strings.HasPrefix(s.metric.Name, prefix) {
			return true
		}
	}
	return false
}
