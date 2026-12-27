package metric

import (
	"errors"
	"fmt"
	"time"
)

const (
	// answerWithin is how long a callback may take before its metric is reported as failing.
	answerWithin = 2 * time.Second
	// secondSample is how soon a Rate or Share gets the sample that gives its first value.
	secondSample = 250 * time.Millisecond
)

func (e *Engine) collect(s *slot, host *Host) {
	done := make(chan outcome, 1)
	go func() {
		var o outcome
		defer func() {
			if p := recover(); p != nil {
				o = outcome{err: fmt.Errorf("the callback crashed: %v", p)}
			}
			done <- o
		}()
		if service, ok := s.metric.When.(Service); ok && e.root == "" {
			if o.err = e.bus.follow(service); o.err != nil {
				return
			}
		}
		if o.sample, o.err = s.sample(host); o.err == nil {
			o.err = s.metric.verify(o.sample)
		}
	}()

	within := max(e.timeout, s.metric.Within)
	late := time.NewTimer(within)
	defer late.Stop()
	select {
	case o := <-done:
		e.finish(s, host.Now, o, true)
	case <-late.C:
		e.finish(s, host.Now, outcome{err: fmt.Errorf("no answer within %v", within)}, false)
		<-done // too late to report, but the next reading can't start before it
		e.mu.Lock()
		s.busy = false
		e.mu.Unlock()
		e.wake()
	}
}

func (e *Engine) finish(s *slot, at time.Time, o outcome, idle bool) {
	e.mu.Lock()
	defer e.mu.Unlock()
	if idle {
		s.busy = false
		defer e.wake()
	}
	if !at.After(s.wrote) {
		s.due = s.wrote.Add(1)
		return
	}
	if e.isUnsettled(s) {
		return // it is read again once that is over
	}
	if errors.Is(o.err, errPending) {
		s.due = at.Add(min(secondSample, s.metric.Beat()))
		return
	}
	s.last = after(s.last, at, o)
	var missing *absent
	gone := errors.As(o.err, &missing)
	if o.err == nil || gone {
		s.failed = 0
	} else {
		s.failed++
	}
	if o.err == nil {
		if e.store != nil && s.metric.Keep.recorded() {
			e.store.add(s.metric, s.last)
		}
	} else if wait, soon := again(s.metric.Beat(), s.failed); (soon || e.hears(s.metric.When, at)) && !gone {
		// From when it ended, which may be long after it began.
		if next := time.Now().Add(wait); next.Before(s.due) {
			s.due = next
		}
	}
	for w := range s.watchers {
		w.deliver(s.last)
	}
}

// read takes one reading outside the usual rounds.
func (e *Engine) read(m Metric) (sample, error) { return e.readAs(e.host(time.Now()), m) }

func (e *Engine) readAs(h *Host, m Metric) (s sample, err error) {
	err = protect(func() error {
		if s, err = m.Read.start()(h); err != nil {
			return err
		}
		return m.verify(s)
	})
	if err != nil {
		s.values = nil // what a callback returns besides an error isn't how it is
	}
	return s, err
}

// protect turns a crash in a callback into an error.
func protect(f func() error) (err error) {
	defer func() {
		if p := recover(); p != nil {
			err = fmt.Errorf("the callback crashed: %v", p)
		}
	}()
	return f()
}

// publish gives windows a reading that was taken after a change, in place of any still under way.
func (e *Engine) publish(m Metric, s sample) {
	now := time.Now()
	e.mu.Lock()
	defer e.mu.Unlock()
	slot := e.slots[m.Name]
	if slot == nil {
		return
	}
	slot.wrote, slot.last, slot.failed = now, after(slot.last, now, outcome{sample: s}), 0
	if e.store != nil && m.Keep.recorded() {
		e.store.add(m, slot.last)
	}
	for w := range slot.watchers {
		w.deliver(slot.last)
	}
}
