package metric

// leave keeps the last reading of a metric that nobody watches any more, for whoever opens a page with it again. It
// runs under the engine's lock.
func (e *Engine) leave(name string, s *slot) {
	if s.last.State != Pending {
		e.lasts[name] = s.last
	}
	delete(e.slots, name)
}

// Last is how a metric was when it was read last, however long ago, and whether it ever was.
func (e *Engine) Last(name string) (Reading, bool) {
	e.mu.Lock()
	defer e.mu.Unlock()
	if s := e.slots[name]; s != nil && s.last.State != Pending {
		return s.last, true
	}
	last, ok := e.lasts[name]
	return last, ok
}
