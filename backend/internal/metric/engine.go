package metric

import (
	"context"
	"sync"
	"time"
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
	// lasts are the last readings of what nobody watches now.
	lasts map[string]Reading
	ears  map[*teller]*ear
	// unsettled is what the names of metrics begin with that are not to be believed for now.
	unsettled []string
}

// NewEngine reads all under root, which is "" outside tests. store may be nil, for no history.
func NewEngine(all []Metric, root string, store *Store) *Engine {
	e := &Engine{
		root: root, metrics: map[string]Metric{}, kick: make(chan struct{}, 1), timeout: answerWithin, glance: glance, trust: trust,
		store: store, slots: map[string]*slot{}, lasts: map[string]Reading{}, ears: map[*teller]*ear{},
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

func (e *Engine) host(now time.Time) *Host {
	h := NewHost(e.root, now)
	h.bus, h.engine = e.bus, e
	return h
}
