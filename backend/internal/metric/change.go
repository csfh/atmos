package metric

import (
	"errors"
	"fmt"
	"io/fs"
	"slices"
	"strings"
	"sync"
	"time"
)

// settleWithin is how long the machine may take to say that it has changed.
const settleWithin = 5 * time.Second

// changes is the part of the engine that changes the machine, and remembers how it was.
type changes struct {
	// settleFor and trialFor replace settleWithin and TrialTime in tests.
	settleFor, trialFor time.Duration

	busy    keyed
	journal journal
}

// keyed gives everything with the same name the same lock.
type keyed struct{ locks sync.Map }

func (k *keyed) lock(name string) (unlock func()) {
	l, _ := k.locks.LoadOrStore(name, &sync.Mutex{})
	l.(*sync.Mutex).Lock()
	return l.(*sync.Mutex).Unlock
}

// Done is what came of a change.
type Done struct {
	// Said is for the user, or "" when it speaks for itself.
	Said string `json:"said,omitempty"`
	// Change is its row in the list of changes. There is none when nothing is another way than before.
	Change Row `json:"change,omitempty"`
}

// Set changes a setting and waits until the machine says so.
func (e *Engine) Set(name string, value any) (Done, error) {
	m, ok := e.metrics[name]
	if !ok {
		return Done{}, fmt.Errorf("unknown metric: %s", name)
	}
	defer e.busy.lock(name)()
	did, err := e.set(m, value)
	return Done{Change: e.note(did)}, err
}

// Do runs an action.
func (e *Engine) Do(name string, given map[string]any) (Done, error) {
	a, ok := actions[name]
	if !ok {
		return Done{}, fmt.Errorf("unknown action: %s", name)
	}
	args, err := a.accept(given)
	if err != nil {
		return Done{}, err
	}
	defer e.busy.lock(a.queue())()
	said, did, err := e.do(a, args)
	return Done{Said: said, Change: e.note(did)}, err
}

// play does steps that were done before. It fails when none of them can be, and else says which couldn't.
func (e *Engine) play(steps []Step) (string, error) {
	var said []string
	var missed Missed
	var last error
	for _, s := range steps {
		says, err := e.step(s)
		if err != nil {
			missed.Add(s.Name, err)
			last = err
		} else if says != "" {
			said = append(said, says)
		}
	}
	if len(missed.reasons) > 0 {
		if missed.count == len(steps) {
			return "", last
		}
		said = append(said, missed.String())
	}
	return strings.Join(said, " "), nil
}

// step does one, without a note of it. It leads to what was there before, so a setting isn't held to its limits.
func (e *Engine) step(s Step) (string, error) {
	if m, ok := e.metrics[s.Name]; ok {
		if err := m.writes(s.Value); err != nil {
			return "", err
		}
		defer e.busy.lock(m.Name)()
		_, err := e.write(m, s.Value)
		return "", err
	}
	a, ok := actions[s.Name]
	if !ok {
		return "", fmt.Errorf("this version of Atmos has no %s", s.Name)
	}
	args, err := a.accept(s.With)
	if err != nil {
		return "", err
	}
	defer e.busy.lock(a.queue())()
	return e.run(a, args, true)
}

// do runs an action, and returns what it changed.
func (e *Engine) do(a Action, args Args) (string, *made, error) {
	if a.Changes == nil {
		said, err := e.run(a, args, false)
		return said, nil, err
	}
	var does Effect
	err := protect(func() (err error) { does, err = a.Changes(e.host(time.Now()), args); return err })
	if err != nil {
		return "", nil, err
	}
	before := e.values(does.Settings)
	said, err := e.run(a, args, false)
	if err != nil {
		if does.Trial && does.Undo != nil && does.Undo.Name == a.Name { // it may have got halfway
			if _, back := e.run(a, does.Undo.With, true); back != nil {
				err = fmt.Errorf("%w. Undoing that failed as well: %s", err, Why(back))
			}
		}
		return "", nil, err
	}
	if does.Settings != nil {
		return said, e.madeOf(a, does, before, e.values(does.Settings)), nil
	}
	return said, does.made(a, args), nil
}

func (e *Engine) run(a Action, args Args, restoring bool) (said string, err error) {
	defer e.refresh()
	h := e.host(time.Now())
	h.restoring = restoring
	err = protect(func() (err error) { said, err = a.Run(h, args); return err })
	return said, err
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
		e.refresh()
		return nil, err
	}
	after, err := e.settle(m, value)
	options := slices.Concat(before.options, after.options)
	if errors.Is(err, errOther) {
		now := after.values[""]
		switch {
		case unread != nil:
			err = errors.New("the new value didn't take effect")
		case m.same(now, was):
			err = errors.New("the change had no effect")
		default:
			// Such as the nearest that the device can do.
			e.refresh()
			return m.made(was, now, options), err
		}
	}
	if err != nil {
		e.refresh()
		return nil, err
	}
	e.publish(m, after)
	e.refresh()
	return m.made(was, value, options), nil
}

func offers(options []Option, value any) bool {
	return slices.ContainsFunc(options, func(o Option) bool { return o.Value == value })
}

// errOther is told beside the setting, which shows its value.
var errOther = errors.New("it changed to a different value than the one you chose")

// settle reads until the machine has the value. Many things take a moment.
func (e *Engine) settle(m Metric, want any) (sample, error) {
	deadline := time.Now().Add(e.settleFor)
	for pause := 10 * time.Millisecond; ; pause = min(2*pause, 400*time.Millisecond) {
		now, err := e.read(m)
		if err == nil && m.same(want, now.values[""]) {
			return now, nil
		}
		if time.Now().Add(pause).After(deadline) {
			if err != nil {
				return now, fmt.Errorf("it was changed, but checking the new value failed: %w", err)
			}
			return now, errOther
		}
		time.Sleep(pause)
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

// refresh reads everything that is watched again, since one change can show in several places.
func (e *Engine) refresh() {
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

// Missed says which settings of many couldn't be changed, by the reason.
type Missed struct {
	reasons []string
	names   map[string][]string
	count   int
}

// Add notes one that couldn't be changed.
func (m *Missed) Add(name string, err error) {
	reason := strings.TrimRight(Why(err), ".")
	if m.names == nil {
		m.names = map[string][]string{}
	}
	if _, had := m.names[reason]; !had {
		m.reasons = append(m.reasons, reason)
	}
	m.names[reason] = append(m.names[reason], name)
	m.count++
}

// CouldNot begins each sentence of what was missed. The window looks for it, and puts the names that the settings have
// on its pages in place of these.
const CouldNot = "Couldn't change "

// String is a sentence for each reason.
func (m Missed) String() string {
	said := make([]string, len(m.reasons))
	for i, reason := range m.reasons {
		said[i] = CouldNot + strings.Join(m.names[reason], ", ") + ": " + reason + "."
	}
	return strings.Join(said, " ")
}

// Code sorts an error for a client the way a reading's State does, and tells what was called off.
func Code(err error) string {
	if errors.Is(err, ErrDismissed) {
		return "dismissed"
	}
	return string(stateOf(err))
}

func stateOf(err error) State {
	var missing absent
	switch {
	case errors.Is(err, fs.ErrNotExist), errors.As(err, &missing):
		return Unavailable
	case errors.Is(err, fs.ErrPermission):
		return Denied
	}
	return Failed
}
