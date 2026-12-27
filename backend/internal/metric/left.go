package metric

import (
	"fmt"
	"slices"
	"time"
)

// Left is something that still is as Atmos left it, and was another way before.
type Left struct {
	// Row says what it is, as in the list of changes. "was" is how it was before the first of them.
	Row Row
	// Back has it that way again, and Why is why that can't be done now, or nil.
	Back Step
	Why  error
}

// Left lists what all the changes made through atmosd have come to. What somebody has changed elsewhere since is
// theirs, and isn't in it.
func (h *Host) Left() []Left {
	if h.engine == nil {
		return nil
	}
	var all []Left
	for _, c := range h.engine.journal.sums() {
		back, still, why := c.Undo[0], false, error(nil)
		if m, ok := h.engine.metrics[c.Name]; ok {
			still, why = h.leftSo(m, c)
		} else if a, ok := actions[back.Name]; ok {
			var does Effect
			why = protect(func() (err error) { does, err = a.Changes(h, back.With); return err })
			still = why != nil || does.made(a, back.With) != nil && does.Was == *c.Now
		}
		if still {
			all = append(all, Left{c.row(), back, why})
		}
	}
	return all
}

// leftSo is whether a setting is as a change left it, and why it can't be as before, if it can't.
func (h *Host) leftSo(m Metric, c *made) (still bool, why error) {
	now, err := h.engine.readAs(h, m)
	was := c.Undo[0].Value
	if err != nil || !m.same(c.Redo[0].Value, now.values[""]) || m.same(was, now.values[""]) {
		return false, nil
	}
	if m.Find != nil && !m.Others && !offers(now.options, was) {
		called := c.WasCalled
		if called == "" {
			called = fmt.Sprint(was)
		}
		return true, fmt.Errorf("%s is not available", called)
	}
	return true, nil
}

// PutBack does what has it as it was before Atmos. That is no change of its own.
func (h *Host) PutBack(left Left) error {
	back := left.Back
	if h.engine != nil {
		defer h.engine.busy.lock(changing([]Step{back})...)()
		_, err := h.engine.step(back)
		return err
	}
	if m, ok := registered[back.Name]; ok {
		if err := m.writes(back.Value); err != nil {
			return err
		}
		return m.Write(NewHost(h.root, time.Now()), back.Value)
	}
	_, err := h.Act(back.Name, back.With)
	return err
}

// Over marks changes as undone, by the setting or the action and by which of several things it changed.
func (h *Host) Over(is func(name, of string) bool) {
	if h.engine == nil {
		return
	}
	j := &h.engine.journal
	j.mu.Lock()
	defer j.mu.Unlock()
	defer j.tell()
	for _, c := range j.all {
		steps := len(c.Undo)
		c.Undo = slices.DeleteFunc(c.Undo, func(s Step) bool {
			if c.Settings != nil {
				return is(s.Name, "")
			}
			return is(c.Name, c.Of)
		})
		if c.Undone || len(c.Undo) == steps {
			continue
		}
		if len(c.Undo) == 0 {
			c.stop()
			c.Undone, c.Undo, c.Redo = true, nil, nil
		}
		j.store.remember(c)
	}
}

// sums joins the changes of each thing that goes from one state to another.
func (j *journal) sums() []*made {
	j.mu.Lock()
	defer j.mu.Unlock()
	var all []*made
	for _, c := range j.all {
		if c.Undone {
			continue
		}
		for _, one := range c.each() {
			i := slices.IndexFunc(all, one.same)
			if i < 0 {
				all = append(all, one)
			} else {
				all[i].At, all[i].Now, all[i].NowCalled, all[i].Redo = one.At, one.Now, one.NowCalled, one.Redo
			}
		}
	}
	return all
}

// each has a change of several settings as one of each, and leaves out what has no states.
func (c *made) each() []*made {
	if c.Settings == nil {
		if !c.states() {
			return nil
		}
		return []*made{{
			At: c.At, Name: c.Name, Of: c.Of, OfCalled: c.OfCalled, What: c.What, Was: c.Was, Now: c.Now,
			WasCalled: c.WasCalled, NowCalled: c.NowCalled, Undo: c.Undo, Redo: c.Redo,
		}}
	}
	var all []*made
	for _, undo := range c.Undo {
		i := slices.IndexFunc(c.Redo, func(s Step) bool { return s.Name == undo.Name })
		was, now := fmt.Sprint(undo.Value), fmt.Sprint(c.Redo[i].Value)
		all = append(all, &made{At: c.At, Name: undo.Name, Was: &was, Now: &now, Undo: []Step{undo}, Redo: []Step{c.Redo[i]}})
	}
	return all
}
