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

// Change sets another metric. It is a part of what the action does that calls it, so it isn't a change of its own. Such an
// action tells its Settings, so that each of them is undone by itself. Undoing holds what it changes, and if it ran the
// action again that would wait for it forever.
func (h *Host) Change(name string, value any) error {
	all := registered
	if h.engine != nil {
		all = h.engine.metrics
	}
	m, ok := all[name]
	if !ok {
		return fmt.Errorf("unknown metric: %s", name)
	}
	if h.engine != nil {
		defer h.engine.busy.lock(name)()
		_, err := h.engine.set(m, value)
		return err
	}
	host := NewHost(h.root, time.Now())
	value, err := m.wanted(host, value)
	if err != nil {
		return err
	}
	return m.Write(host, value)
}

// Act runs an action without the engine and its journal.
func (h *Host) Act(name string, given Args) (string, error) {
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
