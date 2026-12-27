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

// Change sets another metric. It is a part of what the action does that calls it, so it isn't a change of its own.
func (h *Host) Change(name string, value any) error {
	return h.step(Step{Name: name, Value: value})
}

func (h *Host) step(s Step) error {
	if h.engine != nil {
		_, err := h.engine.step(s)
		return err
	}
	if _, ok := actions[s.Name]; ok {
		_, err := h.Act(s.Name, s.With)
		return err
	}
	m, ok := registered[s.Name]
	if !ok {
		return fmt.Errorf("unknown metric: %s", s.Name)
	}
	host := NewHost(h.root, time.Now())
	value, err := m.wanted(host, s.Value)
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
