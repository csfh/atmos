package metric

import "slices"

// Undo takes back a change, or for "" the last one that can be.
func (e *Engine) Undo(id string) (Done, error) { return e.turn(id, false) }

// Redo makes a change again that was undone, or for "" the last one that was.
func (e *Engine) Redo(id string) (Done, error) { return e.turn(id, true) }

// turning is the lock of whatever undoes a change, makes it again or keeps it: each takes a while, and only one of
// them can happen to a change.
const turning = "the journal"

func (e *Engine) turn(id string, forth bool) (Done, error) {
	defer e.busy.lock(turning)()
	return e.turnLocked(id, forth)
}

func (e *Engine) turnLocked(id string, forth bool) (Done, error) {
	c, steps, free, err := e.claim(id, forth)
	if err != nil {
		return Done{}, err
	}
	defer free()
	done, err := e.play(steps)
	if err != nil {
		return Done{}, err
	}
	j := &e.journal
	j.mu.Lock()
	defer j.mu.Unlock()
	defer j.tell()
	c.stop()
	c.Undone = !forth
	j.turns++
	c.Turn = j.turns
	if forth {
		e.try(c)
	}
	j.store.remember(c)
	done.Change = j.told(c)
	return done, nil
}

// claim finds a change, and until it is freed nobody else changes what that changed. What was set while this waited for
// that counts: then it may be another change that is the last one, or this one can't be undone any more.
func (e *Engine) claim(id string, forth bool) (c *made, steps []Step, free func(), err error) {
	for {
		if c, steps, err = e.journal.find(id, forth); err != nil {
			return nil, nil, nil, err
		}
		free = e.busy.lock(changing(steps)...)
		again, now, err := e.journal.find(id, forth)
		if err == nil && again == c && slices.EqualFunc(steps, now, Step.is) {
			return c, steps, free, nil
		}
		free()
	}
}
