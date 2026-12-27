package metric

import (
	"cmp"
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"
	"sync"
	"time"
)

const (
	// TrialTime is how long a change on trial stays unless it is kept.
	TrialTime = 15 * time.Second
	// sliding is how soon one change follows another of the same thing to be the same change.
	sliding = 2 * time.Second
	// journalLimit is how many changes are remembered, besides the first and the last of each thing.
	journalLimit = 500
	// listed is how many of them are in the list.
	listed = 100
)

// journal is what was changed through atmosd, and how to take it back. The store has a copy on disk.
type journal struct {
	mu sync.Mutex
	// all are in the order in which they were first made.
	all  []*made
	last int64
	// turns counts each time that something was made, undone or made again.
	turns int64
	store *Store
	// tell says that something in here has changed.
	tell func()
}

// made is one change.
type made struct {
	id int64
	// At is when it was made, in Unix milliseconds, and Turn is when it was made, undone or made again last.
	At   int64 `json:"at"`
	Turn int64 `json:"turn"`
	// Name is the setting or the action, and Of is which of several things that changed. Item is that thing as the
	// action takes it. It is left out where it might be a secret.
	Name string `json:"name"`
	Of   string `json:"of,omitempty"`
	Item string `json:"item,omitempty"`
	// OfCalled and What are those of the Effect.
	OfCalled string `json:"of_called,omitempty"`
	What     string `json:"what,omitempty"`
	// Was and Now are missing where that can't be said. A setting has its value here, and what that is called
	// where it was chosen, if that is something else: a headset that is unplugged can't be asked any more.
	Was       *string `json:"was,omitempty"`
	Now       *string `json:"now,omitempty"`
	WasCalled string  `json:"was_called,omitempty"`
	NowCalled string  `json:"now_called,omitempty"`
	// Settings are those that an action changed.
	Settings []string `json:"settings,omitempty"`
	Undo     []Step   `json:"undo,omitempty"`
	Redo     []Step   `json:"redo,omitempty"`
	Undone   bool     `json:"undone,omitempty"`
	// Trial is that it has to be kept each time that it is made. Until is when it is taken back, or 0.
	Trial bool  `json:"trial,omitempty"`
	Until int64 `json:"until,omitempty"`

	secret bool
	timer  *time.Timer
}

// made is the change of a setting. was is nil when that couldn't be read.
func (m Metric) made(was, now any, options []Option) *made {
	text := func(v any) *string { s := fmt.Sprint(v); return &s }
	c := &made{Name: m.Name, Now: text(now), NowCalled: m.called(now, options), Redo: []Step{{Name: m.Name, Value: now}}}
	if was != nil {
		c.Was, c.WasCalled, c.Undo, c.Trial = text(was), m.called(was, options), []Step{{Name: m.Name, Value: was}}, bool(m.Trial)
	}
	return c
}

// called is what a value is called where it is chosen, or "" where it goes by itself. What isn't offered any more may
// still have a name.
func (m Metric) called(v any, options []Option) string {
	value := fmt.Sprint(v)
	label := value
	if i := slices.IndexFunc(options, func(o Option) bool { return o.Value == v }); i >= 0 {
		label = options[i].Label
	} else if m.Called != nil {
		label = m.Called(value)
	}
	if label == value {
		return ""
	}
	return label
}

// made is the change that an action made, or nil if that was none.
func (does Effect) made(a Action, args Args) *made {
	nothing := does.Of == "" && does.Now == "" && does.Undo == nil
	if nothing || does.Was == does.Now && does.Was != "" {
		return nil
	}
	c := &made{
		Name: a.Name, Of: does.Of, OfCalled: does.OfCalled, What: does.What,
		Redo: []Step{{Name: a.Name, With: args}}, Trial: does.Trial, secret: does.Secret,
	}
	if does.Of != "" && len(a.Takes) > 0 {
		if item := args.Text(a.Takes[0].Name); !does.Secret || item == does.Of {
			c.Item = item
		}
	}
	if does.Was != "" {
		c.Was = &does.Was
	}
	if does.Now != "" {
		c.Now = &does.Now
	}
	if does.Called != nil {
		c.WasCalled, c.NowCalled = does.Called(does.Was), does.Called(does.Now)
	}
	if does.Undo != nil {
		c.Undo = []Step{*does.Undo}
	}
	return c
}

// madeOf is a change of several settings at once, by how they were before and are after it.
func (e *Engine) madeOf(a Action, does Effect, before, after map[string]any) *made {
	c := &made{Name: a.Name, Of: does.Of}
	for _, name := range does.Settings {
		was, known := before[name]
		now, still := after[name]
		if known && still && was != now {
			c.Settings = append(c.Settings, name)
			c.Undo = append(c.Undo, Step{Name: name, Value: was})
			c.Redo = append(c.Redo, Step{Name: name, Value: now})
			c.Trial = c.Trial || bool(e.metrics[name].Trial)
		}
	}
	if c.Settings == nil {
		return nil
	}
	return c
}

// states is whether it goes from one state to another, which can be joined with the next one.
func (c *made) states() bool {
	return c.Was != nil && c.Now != nil && len(c.Undo) == 1 && len(c.Redo) == 1
}

func (c *made) same(other *made) bool { return c.Name == other.Name && c.Of == other.Of }

// load begins with what is on disk. What was on trial then is asked about again.
func (j *journal) load(store *Store, tell func(), again func(*made)) {
	j.store, j.tell, j.all = store, tell, store.journal()
	for _, c := range j.all {
		j.last, j.turns = max(j.last, c.id), max(j.turns, c.Turn)
		if c.Until != 0 {
			again(c)
		}
	}
}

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

func byTurn(a, b *made) int { return cmp.Compare(a.Turn, b.Turn) }

// prune forgets the oldest. What a thing was at first, and was made last, stays for as long as there is a change
// of it, so that everything can be put back.
func (j *journal) prune() {
	if len(j.all) <= journalLimit {
		return
	}
	last := map[string]*made{}
	for _, c := range j.all {
		for _, thing := range c.things() {
			last[thing] = c
		}
	}
	first, old := map[string]bool{}, len(j.all)-journalLimit
	var kept []*made
	for i, c := range j.all {
		keep := i >= old || c.Until != 0
		for _, thing := range c.things() {
			keep = keep || !first[thing] || last[thing] == c
			first[thing] = true
		}
		if keep {
			kept = append(kept, c)
		} else {
			j.store.forget(c.id)
		}
	}
	j.all = kept
}

// things are the settings that it changed, or the one thing that an action changed.
func (c *made) things() []string {
	if c.Settings != nil {
		return c.Settings
	}
	return []string{strings.TrimSpace(c.Name + " " + c.Of)}
}

// can says why a change can't be undone, or made again.
func (j *journal) can(c *made, forth bool) error {
	switch {
	case forth && !c.Undone:
		return errors.New("this change wasn't undone")
	case forth && c.Redo == nil:
		return errors.New("something else was changed since, so this can't be made again")
	case !forth && c.Undone:
		return errors.New("this change was already undone")
	case !forth && c.Undo == nil:
		return errors.New("this change can't be undone")
	}
	for _, other := range j.all {
		if !forth && !other.Undone && other.Turn > c.Turn && other.same(c) && c.states() {
			return errors.New("it was changed again since, so undo that first")
		}
	}
	return nil
}

// next is what is undone, or made again, when nobody says which: the last one that can be.
func (j *journal) next(forth bool) *made {
	var next *made
	for _, c := range j.all {
		if j.can(c, forth) == nil && (next == nil || c.Turn > next.Turn) {
			next = c
		}
	}
	return next
}

// find is the change with this id, or the next one for "", with what it takes to undo it or to make it again.
func (j *journal) find(id string, forth bool) (*made, []Step, error) {
	j.mu.Lock()
	defer j.mu.Unlock()
	c := j.next(forth)
	if id != "" {
		var err error
		if c, err = j.byID(id); err != nil {
			return nil, nil, err
		}
		if err := j.can(c, forth); err != nil {
			return nil, nil, err
		}
	}
	switch {
	case c == nil && forth:
		return nil, nil, errors.New("there is nothing to redo")
	case c == nil:
		return nil, nil, errors.New("there is nothing to undo")
	case forth:
		return c, c.Redo, nil
	}
	return c, c.Undo, nil
}

func (j *journal) byID(id string) (*made, error) {
	n, err := strconv.ParseInt(id, 10, 64)
	i := slices.IndexFunc(j.all, func(c *made) bool { return c.id == n })
	if err != nil || i < 0 {
		return nil, errors.New("there is no such change")
	}
	return j.all[i], nil
}

// had is what a value of a setting was called when it had it, and whether it ever did.
func (j *journal) had(name string, value any) (called string, ever bool) {
	j.mu.Lock()
	defer j.mu.Unlock()
	called = fmt.Sprint(value)
	is := func(all []Step) bool { return slices.ContainsFunc(all, Step{Name: name, Value: value}.is) }
	for _, c := range j.all {
		was, now := is(c.Undo), is(c.Redo)
		ever = ever || was || now
		if c.Name == name && was {
			called = cmp.Or(c.WasCalled, called)
		}
		if c.Name == name && now {
			called = cmp.Or(c.NowCalled, called)
		}
	}
	return called, ever
}

// Journal lists the changes made through atmosd, latest first.
func (h *Host) Journal() ([]Row, error) {
	if h.engine == nil {
		return nil, nil
	}
	j := &h.engine.journal
	j.mu.Lock()
	defer j.mu.Unlock()
	undo, redo := j.next(false), j.next(true)
	rows := []Row{}
	for _, c := range slices.Backward(j.all) {
		if len(rows) == listed {
			break
		}
		next := ""
		switch c {
		case undo:
			next = "undo"
		case redo:
			next = "redo"
		}
		rows = append(rows, j.row(c, next))
	}
	return rows, nil
}

// row says what was changed.
func (c *made) row() Row {
	row := Row{"at": float64(c.At), "name": c.Name}
	what, was, now := c.What, c.WasCalled, c.NowCalled
	if between := actions[c.Name].Between; between != nil && c.Was != nil && c.Now != nil {
		w, from, to := between(*c.Was, *c.Now)
		what, was, now = cmp.Or(w, what), cmp.Or(from, was), cmp.Or(to, now)
	}
	for column, text := range map[string]string{
		"of": c.Of, "of_called": c.OfCalled, "what": what, "item": c.Item, "was_called": was, "now_called": now,
	} {
		if text != "" {
			row[column] = text
		}
	}
	for column, text := range map[string]*string{"was": c.Was, "now": c.Now} {
		if text != nil {
			row[column] = *text
		}
	}
	return row
}

// told is the row of one change.
func (j *journal) told(c *made) Row {
	switch c {
	case j.next(false):
		return j.row(c, "undo")
	case j.next(true):
		return j.row(c, "redo")
	}
	return j.row(c, "")
}

// row is a change for a client. next is what it is the next one for: "undo", "redo", or "".
func (j *journal) row(c *made, next string) Row {
	row := c.row()
	row["id"] = strconv.FormatInt(c.id, 10)
	if c.Settings != nil {
		row["settings"] = c.Settings
	}
	if next != "" {
		row["next"] = next
	}
	for column, on := range map[string]bool{"undone": c.Undone, "undo": j.can(c, false) == nil, "redo": j.can(c, true) == nil} {
		if on {
			row[column] = true
		}
	}
	if c.Until != 0 {
		row["until"] = float64(c.Until)
	}
	return row
}
