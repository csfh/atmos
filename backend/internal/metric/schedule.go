package metric

import (
	"context"
	"os"
	"path/filepath"
	"time"
)

const (
	// retry is how soon a failed reading that no clock would repeat, or none for a while, is tried again. One
	// that a clock does repeat waits longer each time, up to patience: its list may come over a network that
	// is down, or from a server that has enough to do.
	retry    = 5 * time.Second
	patience = 5 * time.Minute
	// seldom is the interval from which on that is too long to wait for a clock.
	seldom = time.Minute
	// settle lets a burst of signals become one reading, and breathe keeps a service that never
	// stops signalling to a few readings a second.
	settle  = 20 * time.Millisecond
	breathe = 250 * time.Millisecond
	// glance is how often to look whether a path that a metric follows has changed.
	glance = 3 * time.Second
	// never is far enough: something else will ask first.
	never = 1000 * time.Hour
)

// Run reads what is watched until ctx ends. Then nobody is asked for a password any more, and what waits for one fails.
func (e *Engine) Run(ctx context.Context) {
	timer := time.NewTimer(time.Hour)
	defer timer.Stop()
	defer e.endPrompts()
	defer e.deafen()
	for {
		timer.Reset(e.round())
		select {
		case <-ctx.Done():
			return
		case <-timer.C:
		case <-e.kick:
		}
	}
}

func (e *Engine) wake() {
	select {
	case e.kick <- struct{}{}:
	default:
	}
}

// round starts every reading that is due and returns how long until the next.
func (e *Engine) round() time.Duration {
	e.mu.Lock()
	defer e.mu.Unlock()
	now := time.Now()
	host := e.host(now)
	wait := e.listen(now)
	for _, s := range e.slots {
		if s.busy {
			continue // finishing wakes Run
		}
		if s.metric.Follows != "" {
			e.follow(s, now)
			wait = min(wait, s.look.Sub(now))
		}
		if !s.due.After(now) {
			s.began, s.due, s.busy = now, now.Add(never), true
			if beat := s.interval(); beat > 0 {
				if e.hears(s.metric.When, now) {
					beat = max(beat, untold)
				}
				s.due = nextDue(now, beat)
			} else if _, signals := s.metric.When.(Service); signals && e.root != "" {
				s.due = now.Add(time.Second) // a fixture can't signal
			}
			go e.collect(s, host)
			continue
		}
		wait = min(wait, s.due.Sub(now))
	}
	return wait
}

// follow makes a metric due once the path it follows has changed and come to rest, so that an
// update of many packages is read at its end and not after each.
func (e *Engine) follow(s *slot, now time.Time) {
	if s.look.After(now) {
		return
	}
	first := s.look.IsZero()
	s.look = now.Add(e.glance)
	var changed time.Time
	if info, err := os.Stat(filepath.Join("/", e.root, s.metric.Follows)); err == nil {
		changed = info.ModTime()
	}
	moving := !first && !changed.Equal(s.changed)
	if s.moving && !moving {
		s.due = now
	}
	s.changed, s.moving = changed, moving
}

// slipped is whether reading it went wrong only now, and is about to be tried again. That is no problem
// yet: most often it goes well then, and what was said of it would be gone as soon as it was read.
func (s *slot) slipped() bool {
	return s.failed == 1 && (s.interval() <= 15*time.Second || s.metric.Beat() >= seldom)
}

// interval is how often to read on a clock. In the background that is only as often as the
// history needs.
func (s *slot) interval() time.Duration {
	beat := s.metric.Beat()
	for w := range s.watchers {
		if !w.background {
			return beat
		}
	}
	if beat == 0 {
		return 0
	}
	return max(beat, s.metric.Keep.step)
}

// again is how soon to read it once more when it went wrong failed times in a row, if that isn't left to its
// clock.
func again(beat time.Duration, failed int) (time.Duration, bool) {
	if beat < seldom {
		return retry, beat == 0
	}
	wait := retry
	for range failed - 1 {
		wait = min(3*wait, patience)
	}
	return wait, true
}

// changed makes everything that waits for source due.
func (e *Engine) changed(source Source) {
	e.mu.Lock()
	defer e.mu.Unlock()
	soon := time.Now().Add(settle)
	for _, s := range e.slots {
		if s.metric.When != source {
			continue
		}
		due := soon
		if rested := s.began.Add(breathe); rested.After(due) {
			due = rested
		}
		if due.Before(s.due) {
			s.due = due
		}
	}
	e.wake()
}

// nextDue puts metrics with the same interval on the same beat, so they share a round. A beat
// closer than half an interval is skipped: it would measure too short a time.
func nextDue(now time.Time, every time.Duration) time.Time {
	due := now.Truncate(every).Add(every).Sub(now)
	if due < every/2 {
		due += every
	}
	return now.Add(due)
}

// readAgain has everything read again that is watched, since one change can show in several places.
func (e *Engine) readAgain() {
	now := time.Now()
	e.mu.Lock()
	defer e.mu.Unlock()
	for _, s := range e.slots {
		if s.metric.Kind != KindTimeseries {
			s.due = now
		}
	}
	e.wake()
}

const (
	// fresh is how old a reading must be for Refresh to repeat it, and rarely is the interval from
	// which on it leaves a metric alone.
	fresh  = 10 * time.Second
	rarely = time.Hour
)

// Refresh reads what is watched again, for somebody who looks once more. What was read a moment
// ago, or is read so rarely because it takes a lot, such as asking a server, keeps its time.
func (e *Engine) Refresh() {
	e.kept.forget()
	now := time.Now()
	e.mu.Lock()
	defer e.mu.Unlock()
	for _, s := range e.slots {
		if s.metric.Kind != KindTimeseries && s.metric.Beat() < rarely && now.Sub(s.began) >= fresh {
			s.due = now
		}
	}
	e.wake()
}
