package metric

import (
	"cmp"
	"errors"
	"fmt"
	"os"
	"slices"
	"strconv"
	"time"
)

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

// try begins the trial of a change that needs one. The caller holds the lock of the journal.
func (e *Engine) try(c *made) {
	if !c.Trial {
		return
	}
	id := strconv.FormatInt(c.id, 10)
	until := time.Now().Add(e.trialFor).UnixMilli()
	c.Until = until
	c.timer = time.AfterFunc(e.trialFor, func() { e.expire(id, until) })
}

// stop ends a trial.
func (c *made) stop() {
	if c.timer != nil {
		c.timer.Stop()
	}
	c.timer, c.Until = nil, 0
}

// expire takes back a change that nobody kept in time, unless it was made once more meanwhile.
func (e *Engine) expire(id string, until int64) {
	defer e.busy.lock(turning)()
	e.journal.mu.Lock()
	c, err := e.journal.byID(id)
	over := err == nil && c.Until == until && c.timer != nil
	e.journal.mu.Unlock()
	if !over {
		return
	}
	if _, err := e.turnLocked(id, false); err != nil {
		// Such as of a display that is unplugged. There is nobody to ask any more.
		fmt.Fprintf(os.Stderr, "atmosd: %s stays, as it couldn't be undone: %v\n", c.Name, err)
		_, _ = e.keepLocked(id)
	}
}

// Keep ends the trial of a change, or for "" of the one that has the least time left: it stays.
func (e *Engine) Keep(id string) (Done, error) {
	defer e.busy.lock(turning)()
	return e.keepLocked(id)
}

func (e *Engine) keepLocked(id string) (Done, error) {
	j := &e.journal
	j.mu.Lock()
	defer j.mu.Unlock()
	var c *made
	if id != "" {
		var err error
		if c, err = j.byID(id); err != nil {
			return Done{}, err
		}
	} else if all := j.trials(); len(all) > 0 {
		c = all[0]
	}
	if c == nil || c.Until == 0 {
		return Done{}, errors.New("this change was already kept or undone")
	}
	c.stop()
	j.store.remember(c)
	j.tell()
	return Done{Change: j.told(c)}, nil
}

// trials are the changes that wait to be kept, the one with the least time left first.
func (j *journal) trials() []*made {
	var all []*made
	for _, c := range j.all {
		if c.Until != 0 {
			all = append(all, c)
		}
	}
	slices.SortFunc(all, func(a, b *made) int { return cmp.Or(cmp.Compare(a.Until, b.Until), cmp.Compare(a.id, b.id)) })
	return all
}

// EndTrials takes back what nobody can keep any more, as atmosd ends.
func (e *Engine) EndTrials() {
	defer e.busy.lock(turning)() // one whose time was just over goes back first
	e.journal.mu.Lock()
	all := e.journal.trials()
	for _, c := range all {
		c.timer.Stop() // and Until stays, for one that can't go back now
		c.timer = nil
	}
	e.journal.mu.Unlock()
	for _, c := range slices.Backward(all) {
		if _, err := e.turnLocked(strconv.FormatInt(c.id, 10), false); err != nil {
			// It is still on trial when atmosd starts again.
			fmt.Fprintf(os.Stderr, "atmosd: %s couldn't be undone: %v\n", c.Name, err)
		}
	}
}
