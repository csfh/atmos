package metric

import (
	"fmt"
	"time"
)

// Value reads another metric in the same round: its value, or a table's rows.
func (h *Host) Value(name string) (any, error) {
	m, ok := registered[name]
	if !ok {
		return nil, fmt.Errorf("unknown metric: %s", name)
	}
	var s sample
	err := protect(func() (err error) {
		if s, err = m.Read.start()(h); err == nil {
			err = m.verify(s)
		}
		return err
	})
	if err != nil {
		return nil, err
	}
	if m.Kind == KindTable {
		return s.rows, nil
	}
	return s.values[""], nil
}

// Takes is whether another metric can be set to a value.
func (h *Host) Takes(name string, value any) bool {
	_, err := registered[name].accept(value)
	return err == nil
}

// Change sets another metric the way a window does.
func (h *Host) Change(name string, value any) error {
	if h.engine != nil {
		return h.engine.Set(name, value)
	}
	m, ok := registered[name]
	if !ok {
		return fmt.Errorf("unknown metric: %s", name)
	}
	value, err := m.accept(value)
	if err != nil {
		return err
	}
	return m.Write(NewHost(h.root, time.Now()), value)
}

// Act runs an action without the engine, for tests.
func (h *Host) Act(name string, given map[string]any) (string, error) {
	a, ok := actions[name]
	if !ok {
		return "", fmt.Errorf("unknown action: %s", name)
	}
	args, err := a.accept(given)
	if err != nil {
		return "", err
	}
	return a.Run(h, args)
}

// Unread lists the watched metrics that can't be read, not those this machine doesn't have, nor those
// that went wrong only once and are soon tried again.
func (h *Host) Unread() ([]Row, error) {
	if h.engine == nil {
		return nil, nil
	}
	h.engine.mu.Lock()
	defer h.engine.mu.Unlock()
	var rows []Row
	for name, s := range h.engine.slots {
		if s.failed > 0 && !s.slipped() {
			rows = append(rows, Row{"name": name, "reason": s.last.Reason})
		}
	}
	return rows, nil
}
