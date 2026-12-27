package metric

import (
	"errors"
	"fmt"
	"io/fs"
	"slices"
	"strings"
	"sync"
	"syscall"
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

// lock takes the locks of these names, always in the same order, so that two who want several can't wait for each other.
func (k *keyed) lock(names ...string) (unlock func()) {
	names = slices.Compact(slices.Sorted(slices.Values(names)))
	for _, name := range names {
		l, _ := k.locks.LoadOrStore(name, &sync.Mutex{})
		l.(*sync.Mutex).Lock()
	}
	return func() {
		for _, name := range names {
			l, _ := k.locks.Load(name)
			l.(*sync.Mutex).Unlock()
		}
	}
}

// Done is what came of a change.
type Done struct {
	// Said is for the user, or "" when it speaks for itself.
	Said string `json:"said,omitempty"`
	// Missed is what couldn't be changed, where other settings were.
	Missed misses `json:"missed,omitempty"`
	// Would is which settings an action would change, that was only asked about that.
	Would []string `json:"would,omitempty"`
	// Change is its row in the list of changes. There is none when nothing is another way than before.
	Change Row `json:"change,omitempty"`
}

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

// play does steps that were done before. It fails when none of them can be, and else tells which couldn't. The caller
// holds the locks of what they change.
func (e *Engine) play(steps []Step) (Done, error) {
	var done Done
	var said []string
	var last error
	failed := 0
	for _, s := range steps {
		did, err := e.step(s)
		if err != nil {
			done.Missed.add(s.Name, err)
			last = err
			failed++
			continue
		}
		done.Missed = append(done.Missed, did.Missed...)
		if did.Said != "" {
			said = append(said, did.Said)
		}
	}
	if failed > 0 && failed == len(steps) {
		return Done{}, last
	}
	done.Said = strings.Join(said, " ")
	return done, nil
}

// changing are the locks of what steps change.
func changing(steps []Step) []string {
	names := make([]string, len(steps))
	for i, s := range steps {
		names[i] = s.Name
		if a, ok := actions[s.Name]; ok {
			names[i] = a.queue()
		}
	}
	return names
}

// step does one, without a note of it. It leads to what was there before, so a setting isn't held to its limits. The
// caller holds its lock.
func (e *Engine) step(s Step) (Done, error) {
	if m, ok := e.metrics[s.Name]; ok {
		if err := m.writes(s.Value); err != nil {
			return Done{}, err
		}
		_, err := e.write(m, s.Value)
		return Done{}, err
	}
	a, ok := actions[s.Name]
	if !ok {
		return Done{}, fmt.Errorf("this version of Atmos has no %s", s.Name)
	}
	args, err := a.accept(s.With)
	if err != nil {
		return Done{}, err
	}
	return e.run(a, args, &s)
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

// Missed are settings that couldn't be changed among others that could, all for the same reason.
type Missed struct {
	Names  []string `json:"names"`
	Reason string   `json:"reason"`
}

type misses []Missed

func (m *misses) add(name string, err error) {
	reason := strings.TrimRight(Why(err), ".")
	i := slices.IndexFunc(*m, func(one Missed) bool { return one.Reason == reason })
	if i < 0 {
		i = len(*m)
		*m = append(*m, Missed{Reason: reason})
	}
	(*m)[i].Names = append((*m)[i].Names, name)
}

// Miss is for an action that changes several settings, and couldn't change this one. It is told beside what the
// action says.
func (h *Host) Miss(name string, err error) { h.missed.add(name, err) }

// WouldChange is for an action that only tells which settings it would change.
func (h *Host) WouldChange(names []string) { h.would = names }

// Told is what was noted so.
func (h *Host) Told() (missed []Missed, would []string) { return h.missed, h.would }

// inTheWay is what is wrong with the machine, whatever an error is about.
var inTheWay = []error{fs.ErrPermission, syscall.ENOSPC, syscall.EDQUOT, syscall.EROFS, syscall.EIO}

// Code sorts an error for a client the way a reading's State does, and tells what was called off, and what was asked for
// in a way that can't work.
func Code(err error) string {
	var bad misasked
	hindered := slices.ContainsFunc(inTheWay, func(why error) bool { return errors.Is(err, why) })
	switch {
	case errors.Is(err, ErrDismissed):
		return "dismissed"
	case errors.As(err, &bad), Subject(err) != "" && !hindered:
		return "bad_request"
	}
	return string(stateOf(err))
}

func stateOf(err error) State {
	var missing *absent
	switch {
	case errors.Is(err, fs.ErrNotExist), errors.As(err, &missing):
		return Unavailable
	case errors.Is(err, fs.ErrPermission):
		return Denied
	}
	return Failed
}
