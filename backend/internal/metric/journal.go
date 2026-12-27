package metric

import (
	"cmp"
	"errors"
	"fmt"
	"slices"
	"strconv"
	"sync"
)

// journal is what was changed through atmosd, and how to take it back. The store has a copy on disk.
type journal struct {
	mu sync.Mutex
	// all are in the order in which they were first made.
	all  []*made
	last int64
	// turns counts each time that something was made, undone or made again.
	turns int64
	store *Store
	// tell says that something in here has changed.
	tell func()
}

// load begins with what is on disk. What was on trial then is asked about again.
func (j *journal) load(store *Store, tell func(), again func(*made)) {
	j.store, j.tell, j.all = store, tell, store.journal()
	for _, c := range j.all {
		j.last, j.turns = max(j.last, c.id), max(j.turns, c.Turn)
		if c.Until != 0 {
			again(c)
		}
	}
}

// can says why a change can't be undone, or made again.
func (j *journal) can(c *made, forth bool) error {
	switch {
	case forth && !c.Undone:
		return errors.New("this change wasn't undone")
	case forth && c.Redo == nil:
		return errors.New("something else was changed since, so this can't be made again")
	case !forth && c.Undone:
		return errors.New("this change was already undone")
	case !forth && c.Undo == nil:
		return errors.New("this change can't be undone")
	}
	for _, other := range j.all {
		if !forth && !other.Undone && other.Turn > c.Turn && other.same(c) && c.states() {
			return errors.New("it was changed again since, so undo that first")
		}
	}
	return nil
}

// next is what is undone, or made again, when nobody says which: the last one that can be.
func (j *journal) next(forth bool) *made {
	var next *made
	for _, c := range j.all {
		if j.can(c, forth) == nil && (next == nil || c.Turn > next.Turn) {
			next = c
		}
	}
	return next
}

// find is the change with this id, or the next one for "", with what it takes to undo it or to make it again.
func (j *journal) find(id string, forth bool) (*made, []Step, error) {
	j.mu.Lock()
	defer j.mu.Unlock()
	c := j.next(forth)
	if id != "" {
		var err error
		if c, err = j.byID(id); err != nil {
			return nil, nil, err
		}
		if err := j.can(c, forth); err != nil {
			return nil, nil, err
		}
	}
	switch {
	case c == nil && forth:
		return nil, nil, errors.New("there is nothing to redo")
	case c == nil:
		return nil, nil, errors.New("there is nothing to undo")
	case forth:
		return c, c.Redo, nil
	}
	return c, c.Undo, nil
}

func (j *journal) byID(id string) (*made, error) {
	n, err := strconv.ParseInt(id, 10, 64)
	i := slices.IndexFunc(j.all, func(c *made) bool { return c.id == n })
	if err != nil || i < 0 {
		return nil, errors.New("there is no such change")
	}
	return j.all[i], nil
}

// had is what a value of a setting was called when it had it, and whether it ever did.
func (j *journal) had(name string, value any) (called string, ever bool) {
	j.mu.Lock()
	defer j.mu.Unlock()
	called = fmt.Sprint(value)
	is := func(all []Step) bool { return slices.ContainsFunc(all, Step{Name: name, Value: value}.is) }
	for _, c := range j.all {
		was, now := is(c.Undo), is(c.Redo)
		ever = ever || was || now
		if c.Name == name && was {
			called = cmp.Or(c.WasCalled, called)
		}
		if c.Name == name && now {
			called = cmp.Or(c.NowCalled, called)
		}
	}
	return called, ever
}
