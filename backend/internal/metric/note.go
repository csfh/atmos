package metric

import (
	"slices"
	"time"
)

// sliding is how soon one change follows another of the same thing to be the same change.
const sliding = 2 * time.Second

// note remembers a change, and returns its row. It is nil when there was none, or when it only took back the
// one before.
func (e *Engine) note(did *made) Row {
	if did == nil {
		return nil
	}
	j := &e.journal
	j.mu.Lock()
	defer j.mu.Unlock()
	defer j.tell()
	did.At = time.Now().UnixMilli()
	// What was undone can't be made again over something new.
	for _, c := range j.all {
		if c.Undone && c.Redo != nil {
			c.Redo = nil
			j.store.remember(c)
		}
	}
	if before := j.goesOn(did); before != nil {
		before.stop()
		before.At, before.Now, before.NowCalled, before.Redo = did.At, did.Now, did.NowCalled, did.Redo
		if *before.Was == *before.Now || before.Undo[0].is(before.Redo[0]) {
			j.all = slices.DeleteFunc(j.all, func(c *made) bool { return c == before })
			j.store.forget(before.id)
			return nil
		}
		did = before
	} else {
		j.last++
		did.id = j.last
		j.all = append(j.all, did)
	}
	j.turns++
	did.Turn = j.turns
	e.try(did)
	j.store.remember(did)
	j.prune()
	return j.told(did)
}

// goesOn is the change that this one only goes on with: of the same thing, on trial or made just now. One that was
// kept is over, or what is on trial next would go back further than to that.
func (j *journal) goesOn(did *made) *made {
	if len(j.all) == 0 || !did.states() {
		return nil
	}
	latest := slices.MaxFunc(j.all, byTurn)
	for _, c := range j.all {
		soon := c == latest && !c.Trial && did.At-c.At < sliding.Milliseconds()
		if !c.Undone && c.states() && c.same(did) && (soon || c.Until != 0) {
			return c
		}
	}
	return nil
}
