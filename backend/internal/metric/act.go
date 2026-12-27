package metric

import (
	"fmt"
	"time"
)

// Do runs an action.
func (e *Engine) Do(name string, given map[string]any) (Done, error) {
	a, ok := actions[name]
	if !ok {
		return Done{}, unknownAction(name)
	}
	args, err := a.accept(given)
	if err != nil {
		return Done{}, err
	}
	defer e.busy.lock(a.queue())()
	return e.do(a, args)
}

// do runs an action, and remembers what it changed.
func (e *Engine) do(a Action, args Args) (Done, error) {
	if a.Changes == nil {
		return e.run(a, args, nil)
	}
	var does Effect
	err := protect(func() (err error) { does, err = a.Changes(e.host(time.Now()), args); return err })
	if err != nil {
		return Done{}, err
	}
	// Each of them is a setting that somebody may be changing just now.
	defer e.busy.lock(does.Settings...)()
	before := e.values(does.Settings)
	done, err := e.run(a, args, nil)
	switch {
	case does.Settings != nil:
		// They tell themselves what was changed, which can be something even if it failed.
		done.Change = e.note(e.madeOf(a, does, before, e.values(does.Settings)))
	case err == nil:
		done.Change = e.note(does.made(a, args))
	case does.Trial && does.Undo != nil && does.Undo.Name == a.Name: // it may have got halfway
		if _, back := e.run(a, does.Undo.With, does.Undo); back != nil {
			err = fmt.Errorf("%w. Undoing that failed as well: %s", err, Why(back))
		}
	}
	return done, err
}

// run does an action. again is the step of a change that it undoes or makes once more, or nil.
func (e *Engine) run(a Action, args Args, again *Step) (done Done, err error) {
	defer e.readAgain()
	defer e.unsettle(a)()
	h := e.host(time.Now())
	if again != nil {
		h.restoring, h.former = true, again.Former
	}
	err = protect(func() (err error) { done.Said, err = a.Run(h, args); return err })
	done.Missed, done.Would = h.missed, h.would
	return done, err
}

// values are how settings are now, but for those that can't be read.
func (e *Engine) values(names []string) map[string]any {
	now, h := map[string]any{}, e.host(time.Now())
	for _, name := range names {
		if s, err := e.readAs(h, e.metrics[name]); err == nil {
			now[name] = s.values[""]
		}
	}
	return now
}
