package metric

import (
	"cmp"
	"errors"
	"fmt"
	"io/fs"
	"slices"
	"strconv"
	"strings"
	"sync"
	"time"
)

const (
	// TrialTime is how long a change on trial stays unless it is kept.
	TrialTime = 15 * time.Second
	// settleWithin is how long the machine may take to say that it has changed.
	settleWithin = 5 * time.Second
)

// changes is the part of the engine that changes the machine.
type changes struct {
	// settleFor and trialFor replace settleWithin and TrialTime in tests.
	settleFor, trialFor time.Duration

	busy   keyed
	trying sync.Mutex
	trials map[string]*trial
}

// trial is a change that is taken back unless somebody keeps it.
type trial struct {
	name string
	// of is the metric or action that made it, and change says what it did, if that is known.
	of, change string
	// was is what a setting was at first.
	was any

	until time.Time
	undo  func() error
	timer *time.Timer
}

func (c *changes) begin() {
	c.settleFor, c.trialFor, c.trials = settleWithin, TrialTime, map[string]*trial{}
}

// keyed gives everything with the same name the same lock.
type keyed struct{ locks sync.Map }

func (k *keyed) lock(name string) (unlock func()) {
	l, _ := k.locks.LoadOrStore(name, &sync.Mutex{})
	l.(*sync.Mutex).Lock()
	return l.(*sync.Mutex).Unlock
}

// Set changes a metric and waits until the machine says so. What it returns is for the user.
func (e *Engine) Set(name string, value any) error {
	m, ok := e.metrics[name]
	if !ok {
		return fmt.Errorf("unknown metric: %s", name)
	}
	value, err := m.accept(value)
	if err != nil {
		return err
	}
	defer e.busy.lock(name)()
	return e.set(m, value, bool(m.Trial))
}

func (e *Engine) set(m Metric, value any, try bool) error {
	before, unread := e.read(m)
	if m.Find != nil && unread == nil && !offers(before.options, value) {
		had := e.store.had(m.Name, value)
		// What somebody wrote themselves is offered only while it is in use. It can come back all the same.
		if !had || !m.Others {
			// A window may still offer it.
			e.publish(m, before)
			if had {
				return fmt.Errorf("%s is no longer available", e.store.called(m.Name, value))
			}
			return fmt.Errorf("%s is not one of the choices", e.store.called(m.Name, value))
		}
	}
	was := before.values[""]
	if unread == nil && m.same(value, was) {
		e.publish(m, before)
		return nil
	}
	if err := protect(func() error { return m.Write(e.host(time.Now()), value) }); err != nil {
		e.refresh()
		return err
	}
	after, err := e.settle(m, value)
	if errors.Is(err, errOther) {
		now := after.values[""]
		if unread != nil {
			err = errors.New("the new value didn't take effect")
		} else if m.same(now, was) {
			err = errors.New("the change had no effect")
		} else {
			// Such as the nearest that the device can do.
			e.store.note(m.Name, was, now, slices.Concat(before.options, after.options)...)
			e.changed(Log)
		}
	}
	if err != nil {
		e.refresh()
		return err
	}
	e.publish(m, after)
	e.refresh()
	e.store.note(m.Name, was, value, slices.Concat(before.options, after.options)...)
	e.changed(Log)
	if try && unread == nil && !e.wentBack(m, value) {
		e.try(trial{name: m.Name, of: m.Name, was: was, undo: func() error { return e.set(m, was, false) }})
	}
	return nil
}

// wentBack ends the trial of a setting that somebody has set to what it was before. There is nothing
// left to keep then, or to take back.
func (e *Engine) wentBack(m Metric, value any) bool {
	e.trying.Lock()
	t := e.trials[m.Name]
	back := t != nil && m.same(value, t.was)
	e.trying.Unlock()
	return back && e.take(m.Name) != nil
}

func offers(options []Option, value any) bool {
	for _, o := range options {
		if o.Value == value {
			return true
		}
	}
	return false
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
func (e *Engine) read(m Metric) (s sample, err error) {
	err = protect(func() error {
		if s, err = m.Read.start()(e.host(time.Now())); err != nil {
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

// Do runs an action and returns what it says.
func (e *Engine) Do(name string, given map[string]any) (string, error) {
	a, ok := actions[name]
	if !ok {
		return "", fmt.Errorf("unknown action: %s", name)
	}
	return e.do(a, given, true)
}

func (e *Engine) do(a Action, given map[string]any, try bool) (string, error) {
	name := a.Name
	args, err := a.accept(given)
	if err != nil {
		return "", err
	}
	defer e.busy.lock(cmp.Or(a.Queue, name))()
	defer e.refresh()
	var undo func(*Host) error
	var said, logs string
	var before Args
	err = protect(func() (err error) {
		if a.Logs != nil {
			logs = a.Logs(e.host(time.Now()), args)
		}
		if a.Back != nil {
			before = a.Back(e.host(time.Now()), args)
		}
		if a.Undo != nil {
			if undo, err = a.Undo(e.host(time.Now()), args); err != nil {
				return err
			}
		}
		said, err = a.Run(e.host(time.Now()), args)
		return err
	})
	note := func(what, ends string, back Args) {
		if a.Logs != nil {
			e.store.noteAction(name, what, ends, back)
			e.changed(Log)
		}
	}
	if undo == nil {
		if err == nil {
			note(logs, "", before)
		}
		return said, err
	}
	back := func() error {
		defer e.refresh()
		return protect(func() error { return undo(e.host(time.Now())) })
	}
	if err != nil {
		_ = back() // it may have got halfway
		return "", err
	}
	note(logs, "", before)
	if !try {
		return said, nil
	}
	e.try(trial{name: a.trial(args), of: name, change: logs, undo: func() error {
		err := back()
		if err == nil {
			if which, _, ok := strings.Cut(logs, ": "); ok {
				_, from, _, _ := made{now: logs}.change()
				note(which+": "+takenBack, from, nil)
			} else {
				note("Taken back", "", nil)
			}
		}
		return err
	}})
	return said, nil
}

// try puts a change on trial. One that is already on trial goes back to how it was at first.
func (e *Engine) try(made trial) {
	e.trying.Lock()
	defer e.trying.Unlock()
	t := e.trials[made.name]
	if t == nil {
		t = &made
		e.trials[t.name] = t
	} else {
		t.timer.Stop()
		t.change = since(t.change, made.change)
	}
	t.until = time.Now().Add(e.trialFor)
	t.timer = time.AfterFunc(e.trialFor, func() { _ = e.Undo(t.name) })
	e.changed(Trials)
}

// since joins two changes of the same thing, "2 → 3" after "1 → 2", to "1 → 3".
func since(first, then string) string {
	const to = " → "
	was, _, known := strings.Cut(first, to)
	_, now, changed := strings.Cut(then, to)
	if !known || !changed {
		return then
	}
	return was + to + now
}

func (e *Engine) take(name string) *trial {
	e.trying.Lock()
	defer e.trying.Unlock()
	t := e.trials[name]
	if t != nil {
		t.timer.Stop()
		delete(e.trials, name)
		e.changed(Trials)
	}
	return t
}

// Keep ends a trial: the change stays.
func (e *Engine) Keep(name string) error {
	if e.take(name) == nil {
		return errors.New("this change was already kept or undone")
	}
	return nil
}

// Undo takes back a change that is on trial.
func (e *Engine) Undo(name string) error {
	t := e.take(name)
	if t == nil {
		return errors.New("this change was already kept or undone")
	}
	defer e.busy.lock(t.of)()
	return t.undo()
}

// EndTrials takes back what nobody can keep any more, as atmosd ends.
func (e *Engine) EndTrials() {
	e.trying.Lock()
	names := make([]string, 0, len(e.trials))
	for name := range e.trials {
		names = append(names, name)
	}
	e.trying.Unlock()
	for _, name := range names {
		_ = e.Undo(name)
	}
}

// Trials lists the changes that are on trial.
func (h *Host) Trials() ([]Row, error) {
	if h.engine == nil {
		return nil, nil
	}
	h.engine.trying.Lock()
	defer h.engine.trying.Unlock()
	var rows []Row
	for name, t := range h.engine.trials {
		row := Row{"name": name, "until": float64(t.until.UnixMilli())}
		if t.change != "" {
			row["change"] = t.change
		}
		rows = append(rows, row)
	}
	// The one that ends first is asked about first.
	slices.SortFunc(rows, func(a, b Row) int {
		return cmp.Or(cmp.Compare(a["until"].(float64), b["until"].(float64)), cmp.Compare(a["name"].(string), b["name"].(string)))
	})
	return rows, nil
}

// Log lists the changes made through atmosd, latest first.
func (h *Host) Log() ([]Row, error) {
	if h.engine == nil {
		return nil, Absent("history isn't available")
	}
	rows, err := h.engine.store.log()
	for _, row := range rows {
		if row["undo"] == true && !h.engine.returns(row) {
			delete(row, "undo")
		}
	}
	return rows, err
}

// returns is whether what the log says of a setting or an action is enough to have it as it was.
func (e *Engine) returns(row Row) bool {
	name, _ := row["name"].(string)
	was, set := row["was"].(string)
	if !set {
		return actions[name].Back != nil
	}
	m, ok := e.metrics[name]
	if !ok || m.Write == nil {
		return false
	}
	_, err := m.logged(was)
	return err == nil
}

// logged is a value as the log has it, which is all text, with its type again.
func (m Metric) logged(text string) (any, error) {
	var value any = text
	var err error
	switch m.Kind {
	case KindToggle:
		value, err = strconv.ParseBool(text)
	case KindLevel:
		value, err = strconv.ParseFloat(text, 64)
	}
	if err != nil {
		return nil, fmt.Errorf("%s can't be %q", m.Name, text)
	}
	return m.accept(value)
}

// Revert takes back a change of the log, whether or not it is on trial. It doesn't go on trial itself: how it was
// before is nothing new, and who asks for it may not be there to keep it.
func (h *Host) Revert(id string) error {
	if h.engine == nil {
		return Absent("history isn't available")
	}
	return h.engine.revert(id)
}

func (e *Engine) revert(id string) error {
	made, err := e.store.standing(id)
	if err != nil {
		return err
	}
	if !made.was.Valid {
		a, ok := actions[made.name]
		if !ok || a.Back == nil || made.back == nil {
			return errors.New("this change can't be undone")
		}
		if e.tries(a.trial(made.back)) {
			return e.Undo(a.trial(made.back))
		}
		if _, err := e.do(a, made.back, false); err != nil {
			return err
		}
		return e.store.undid(made.id)
	}
	m, ok := e.metrics[made.name]
	if !ok || m.Write == nil {
		return errors.New("this change can't be undone")
	}
	was, err := m.logged(made.was.String)
	if err != nil {
		return err
	}
	if e.tries(m.Name) {
		return e.Undo(m.Name)
	}
	defer e.busy.lock(m.Name)()
	now, unread := e.read(m)
	if then, err := m.logged(made.now); unread == nil && err == nil && !m.same(then, now.values[""]) {
		return errors.New("it was changed outside Atmos since")
	}
	if err := e.set(m, was, false); err != nil {
		return err
	}
	return e.store.undid(made.id)
}

func (e *Engine) tries(name string) bool {
	e.trying.Lock()
	defer e.trying.Unlock()
	return e.trials[name] != nil
}

// Code sorts an error for a client the way a reading's State does, and tells what was called off.
func Code(err error) string {
	if errors.Is(err, Dismissed) {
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
