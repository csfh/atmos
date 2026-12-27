package metric

import (
	"errors"
	"fmt"
	"slices"
	"time"
)

// Set changes a setting and waits until the machine says so.
func (e *Engine) Set(name string, value any) (Done, error) {
	m, ok := e.metrics[name]
	if !ok {
		return Done{}, unknownMetric(name)
	}
	defer e.busy.lock(name)()
	did, err := e.set(m, value)
	return Done{Change: e.note(did)}, err
}

// set changes a setting, and returns what was changed, which can be something even if that failed.
func (e *Engine) set(m Metric, value any) (*made, error) {
	value, err := m.wanted(e.host(time.Now()), value)
	if err != nil {
		return nil, err
	}
	return e.write(m, value)
}

// write is set for a value in the form that the machine has it in.
func (e *Engine) write(m Metric, value any) (*made, error) {
	before, unread := e.read(m)
	if m.Find != nil && unread == nil && !offers(before.options, value) {
		called, had := e.journal.had(m.Name, value)
		// What somebody wrote themselves is offered only while it is in use. It can come back all the same.
		if !had || !m.Others {
			// A window may still offer it.
			e.publish(m, before)
			if had {
				return nil, About("value", fmt.Errorf("%s is no longer available", called))
			}
			return nil, About("value", fmt.Errorf("%s is not one of the choices", called))
		}
	}
	was := before.values[""]
	if unread == nil && m.same(value, was) {
		e.publish(m, before)
		return nil, nil
	}
	if err := protect(func() error { return m.Write(e.host(time.Now()), value) }); err != nil {
		e.readAgain()
		return nil, err
	}
	defer e.readAgain()
	after, err := e.settle(m, value)
	options, now := slices.Concat(before.options, after.options), after.values[""]
	switch {
	case err == nil:
		e.publish(m, after)
	case !errors.Is(err, errOther):
		// It was written, so there has to be a way back to what it was, if that is known.
	case unread != nil:
		return nil, errors.New("the new value didn't take effect")
	case m.same(now, was):
		return nil, errors.New("the change had no effect")
	default:
		// Such as the nearest that the device can do.
		value = now
	}
	return m.made(was, value, options), err
}

func offers(options []Option, value any) bool {
	return slices.ContainsFunc(options, func(o Option) bool { return o.Value == value })
}
