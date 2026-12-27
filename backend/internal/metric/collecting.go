package metric

import "fmt"

// Collect turns reading in the background on or off, and remembers it. Windows still get live
// readings while it is off, but nothing is added to the history.
func (e *Engine) Collect(on bool) error {
	e.switching.Lock()
	defer e.switching.Unlock()
	if err := e.store.setCollecting(on); err != nil {
		return err
	}
	switch {
	case on && e.pause == nil:
		e.resume()
	case !on && e.pause != nil:
		e.pause()
		e.pause = nil
	}
	e.changed(Collecting)
	return nil
}

// Save writes the waiting history to disk. When that starts or stops failing, whoever watches
// Collecting hears of it.
func (e *Engine) Save() error {
	_, before := e.store.Collecting()
	err := e.store.Flush()
	if _, now := e.store.Collecting(); (now == nil) != (before == nil) {
		e.changed(Collecting)
	}
	return err
}

func (e *Engine) resume() {
	var recorded []string
	for name, m := range e.metrics {
		if m.Keep.recorded() {
			recorded = append(recorded, name)
		}
	}
	e.pause, _ = e.watch(recorded, &watcher{background: true, deliver: func(Reading) {}})
}

// Collecting is whether atmosd reads in the background for its history.
func (h *Host) Collecting() (bool, error) {
	if h.engine == nil {
		return false, Absent("history isn't available")
	}
	return h.engine.store.Collecting()
}

// Collect turns that on or off.
func (h *Host) Collect(on bool) error {
	if h.engine == nil {
		return Absent("history isn't available")
	}
	return h.engine.Collect(on)
}

// Collecting is whether readings are added to the history.
func (s *Store) Collecting() (bool, error) {
	if err := s.missing(); err != nil {
		return false, err
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	if s.broken != nil {
		return false, fmt.Errorf("the history can't be saved: %w", s.broken)
	}
	return s.collecting, nil
}

func (s *Store) setCollecting(on bool) error {
	if err := s.missing(); err != nil {
		return err
	}
	s.writing.Lock()
	defer s.writing.Unlock()
	if _, err := s.db.Exec(`insert into meta values('collecting', ?) on conflict do update set value = excluded.value`, on); err != nil {
		return err
	}
	s.mu.Lock()
	defer s.mu.Unlock()
	s.collecting = on
	return nil
}
