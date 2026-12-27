package metric

import (
	"context"
	"errors"
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"sync"
	"time"
)

// State is how the last reading of a metric went.
type State string

const (
	// OK: the values were read at At.
	OK State = "ok"
	// Pending: nothing has been read yet.
	Pending State = "pending"
	// Stale: the last reading failed; the values are the good ones from At.
	Stale State = "stale"
	// Unavailable: this machine doesn't have it.
	Unavailable State = "unavailable"
	// Denied: atmosd isn't allowed to read it.
	Denied State = "denied"
	// Failed: reading it went wrong, and no earlier value exists.
	Failed State = "failed"
)

// Reading is the answer for one metric. Values and Rows are only set when they were really read:
// a failure never comes with a made-up value.
type Reading struct {
	Name   string `json:"name"`
	State  State  `json:"state"`
	Reason string `json:"reason,omitempty"`
	// Lacks is the thing that isn't there, for one that is unavailable, and Mend the action that would help.
	Lacks string `json:"lacks,omitempty"`
	Mend  *Step  `json:"mend,omitempty"`
	// At is when it was read, in Unix milliseconds.
	At     int64  `json:"at,omitempty"`
	Values Values `json:"values,omitzero"`
	// Rows is a Table's. It is empty, not missing, when there are none.
	Rows []Row `json:"rows,omitzero"`
	// Options is what a Choice that finds its options can be now.
	Options []Option `json:"options,omitempty"`
}

const (
	// answerWithin is how long a callback may take before its metric is reported as failing.
	answerWithin = 2 * time.Second
	// secondSample is how soon a Rate or Share gets the sample that gives its first value.
	secondSample = 250 * time.Millisecond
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
	// fresh is how old a reading must be for Refresh to repeat it, and rarely is the interval from
	// which on it leaves a metric alone.
	fresh  = 10 * time.Second
	rarely = time.Hour
	// glance is how often to look whether a path that a metric follows has changed.
	glance = 3 * time.Second
	// never is far enough: something else will ask first.
	never = 1000 * time.Hour
)

// Engine reads metrics while a window watches them, and those with a history also in the
// background while it is collecting.
type Engine struct {
	root    string
	metrics map[string]Metric
	kick    chan struct{}
	timeout time.Duration
	glance  time.Duration
	trust   time.Duration
	bus     *bus
	store   *Store
	// prompts ends those that ask for a password.
	prompts    context.Context
	endPrompts func()

	// switching orders Collect calls, which write to disk and so can't hold mu.
	switching sync.Mutex
	pause     func()

	changes
	kept kept

	mu    sync.Mutex
	slots map[string]*slot
	ears  map[*teller]*ear
}

// slot is a metric being read. It is dropped with its last watcher, and its sampler's memory
// with it.
type slot struct {
	metric   Metric
	sample   sampler
	watchers map[*watcher]struct{}
	began    time.Time
	due      time.Time
	busy     bool
	last     Reading
	// failed is how many times in a row reading it went wrong. That there is no such thing isn't wrong.
	failed int
	// wrote is when it was last changed from here. A reading begun by then is out of date.
	wrote time.Time
	// For a metric that follows a path: when to look at it next, its time of change when last
	// looked at, and whether it was changing then.
	look    time.Time
	changed time.Time
	moving  bool
}

type watcher struct {
	deliver    func(Reading)
	background bool
}

// NewEngine reads all under root, which is "" outside tests. store may be nil, for no history.
func NewEngine(all []Metric, root string, store *Store) *Engine {
	e := &Engine{
		root: root, metrics: map[string]Metric{}, kick: make(chan struct{}, 1), timeout: answerWithin, glance: glance, trust: trust,
		store: store, slots: map[string]*slot{}, ears: map[*teller]*ear{},
	}
	e.settleFor, e.trialFor = settleWithin, TrialTime
	e.prompts, e.endPrompts = context.WithCancel(context.Background())
	e.bus = newBus(func(s Service) { e.changed(s) })
	for _, m := range all {
		e.metrics[m.Name] = m
	}
	e.journal.load(store, func() { e.changed(Log) }, e.try)
	if collecting, err := store.Collecting(); err == nil && collecting {
		e.resume()
	}
	return e
}

// Collect turns reading in the background on or off, and remembers it. Windows still get live
// readings while it is off, but nothing is added to the history.
func (e *Engine) Collect(on bool) error {
	e.switching.Lock()
	defer e.switching.Unlock()
	if err := e.store.setCollecting(on); err != nil {
		return err
	}
	switch {
	case on && e.pause == nil:
		e.resume()
	case !on && e.pause != nil:
		e.pause()
		e.pause = nil
	}
	e.changed(Collecting)
	return nil
}

// Save writes the waiting history to disk. When that starts or stops failing, whoever watches
// Collecting hears of it.
func (e *Engine) Save() error {
	_, before := e.store.Collecting()
	err := e.store.Flush()
	if _, now := e.store.Collecting(); (now == nil) != (before == nil) {
		e.changed(Collecting)
	}
	return err
}

// Answers returns once the engine can be asked for something, which one that hangs never can: whatever is asked of it
// takes one of these locks, and each is only held for a moment.
func (e *Engine) Answers() {
	for _, l := range []sync.Locker{&e.mu, &e.journal.mu} {
		func() {
			l.Lock()
			defer l.Unlock()
		}()
	}
}

func (e *Engine) resume() {
	var recorded []string
	for name, m := range e.metrics {
		if m.Keep.recorded() {
			recorded = append(recorded, name)
		}
	}
	e.pause, _ = e.watch(recorded, &watcher{background: true, deliver: func(Reading) {}})
}

// Watch calls deliver with what is known of each metric now, and again after every reading, until
// cancel. deliver runs under the engine's lock: it must return at once and not call the engine.
func (e *Engine) Watch(names []string, deliver func(Reading)) (cancel func(), err error) {
	return e.watch(names, &watcher{deliver: deliver})
}

func (e *Engine) watch(names []string, w *watcher) (cancel func(), err error) {
	e.mu.Lock()
	defer e.mu.Unlock()
	for _, name := range names {
		if _, ok := e.metrics[name]; !ok {
			return nil, unknownMetric(name)
		}
	}
	now := time.Now()
	for _, name := range names {
		s := e.slots[name]
		if s == nil {
			m := e.metrics[name]
			s = &slot{
				metric: m, sample: m.Read.start(), watchers: map[*watcher]struct{}{},
				last: Reading{Name: name, State: Pending},
			}
			e.slots[name] = s
		}
		if _, repeated := s.watchers[w]; repeated {
			continue
		}
		s.watchers[w] = struct{}{}
		w.deliver(s.last)
		// A window wants it sooner than the background did.
		if beat := s.interval(); beat > 0 {
			if sooner := nextDue(now, beat); sooner.Before(s.due) {
				s.due = sooner
			}
		}
	}
	e.wake()
	return func() {
		e.mu.Lock()
		defer e.mu.Unlock()
		for _, name := range names {
			if s := e.slots[name]; s != nil {
				delete(s.watchers, w)
				if len(s.watchers) == 0 {
					delete(e.slots, name)
				}
			}
		}
		e.wake() // for what nobody listens to any more
	}, nil
}

// slipped is whether reading it went wrong only now, and is about to be tried again. That is no problem
// yet: most often it goes well then, and what was said of it would be gone as soon as it was read.
func (s *slot) slipped() bool {
	return s.failed == 1 && (s.interval() <= 15*time.Second || s.metric.Beat() >= seldom)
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

// Get returns one reading of each metric, waiting for those not read yet until ctx ends.
func (e *Engine) Get(ctx context.Context, names []string) ([]Reading, error) {
	var mu sync.Mutex
	got := map[string]Reading{}
	news := make(chan struct{}, 1)
	cancel, err := e.Watch(names, func(r Reading) {
		mu.Lock()
		got[r.Name] = r
		mu.Unlock()
		select {
		case news <- struct{}{}:
		default:
		}
	})
	if err != nil {
		return nil, err
	}
	defer cancel()
	for {
		mu.Lock()
		out, waiting := make([]Reading, 0, len(names)), false
		for _, name := range names {
			out = append(out, got[name])
			waiting = waiting || got[name].State == Pending
		}
		mu.Unlock()
		if !waiting {
			return out, nil
		}
		select {
		case <-news:
		case <-ctx.Done():
			return out, nil
		}
	}
}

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

func (e *Engine) host(now time.Time) *Host {
	h := NewHost(e.root, now)
	h.bus, h.engine = e.bus, e
	return h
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

type outcome struct {
	sample
	err error
}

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

// after is the reading that follows last. Values are never changed once delivered.
func after(last Reading, at time.Time, o outcome) Reading {
	if o.err == nil {
		return Reading{Name: last.Name, State: OK, At: at.UnixMilli(), Values: maps.Clone(o.values), Rows: o.rows, Options: o.options}
	}
	next := last
	next.State, next.Reason, next.Lacks, next.Mend = stateOf(o.err), Why(o.err), "", nil
	if missing := (*absent)(nil); errors.As(o.err, &missing) {
		next.Lacks, next.Mend = missing.lacks, missing.mend
	}
	if last.At != 0 {
		next.State = Stale
	}
	return next
}
