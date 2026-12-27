package metric

import (
	"errors"
	"slices"
	"sync/atomic"
	"testing"
	"time"
)

func TestATrialEndsWhereItBeganUnlessItIsKept(t *testing.T) {
	b := &box{value: 20.0}
	e := running(t, nil, b.level(true))
	change(t, e, "a.level", 40.0, 60.0) // the second one must not make 40 the way back
	rows, _ := e.host(time.Now()).Journal()
	if len(rows) != 1 || rows[0]["until"] == nil || toldOf(rows[0]) != "a.level: 20 → 60" {
		t.Errorf("on trial: %v", rows)
	}
	eventually(t, "taken back", func() bool { return b.get() == 20.0 })
	eventually(t, "undone", func() bool { return slices.Equal(told(t, e), []string{"a.level: 20 → 60 (undone)"}) })
	wants(t, keep(e, "1"), "already kept or undone")
	wants(t, keep(e, ""), "already kept or undone")
	wants(t, keep(e, "99"), "there is no such change")

	change(t, e, "a.level", 40.0)
	if err := keep(e, ""); err != nil {
		t.Fatal(err)
	}
	time.Sleep(2 * e.trialFor)
	if b.get() != 40.0 {
		t.Errorf("a kept change became %v", b.get())
	}
	// Making it again can leave the screen as unusable as it did the first time. Taking it back can't.
	if done, err := e.Undo(""); err != nil || done.Change["until"] != nil {
		t.Error(done, err)
	}
	if done, err := e.Redo(""); err != nil || done.Change["until"] == nil {
		t.Error(done, err)
	}
	eventually(t, "taken back again", func() bool { return b.get() == 20.0 })

	// Whoever sets it back has answered. It stays, and nothing is asked.
	change(t, e, "a.level", 60.0, 80.0, 20.0)
	if on := marked(t, e, "until", nil); len(on) != len(told(t, e)) {
		t.Errorf("still on trial: %q", told(t, e))
	}
}

// What was written has a way back, also when nobody can say what came of it.
func TestAChangeThatCantBeCheckedIsOnTrialAllTheSame(t *testing.T) {
	b := &box{value: 20.0}
	level := b.level(true).(Level)
	var blind atomic.Bool
	read := level.Read
	level.Read = func(h *Host) (float64, error) {
		if blind.Load() && b.get() == 40.0 {
			return 0, errors.New("nothing to see")
		}
		return read(h)
	}
	e := running(t, nil, level)
	blind.Store(true)
	done, err := e.Set("a.level", 40.0)
	wants(t, err, "checking the new value failed")
	if done.Change["until"] == nil || b.get() != 40.0 {
		t.Errorf("%v at %v", done.Change, b.get())
	}
	eventually(t, "taken back", func() bool { return b.get() == 20.0 })
}

// A change to one of several things must not be left when another was changed just before.
func TestEachIsOnTrialByItself(t *testing.T) {
	all := &lamps{is: map[string]string{"A": "1", "B": "1"}}
	all.offer(t, true)
	e := running(t, nil)
	e.trialFor = time.Minute
	light(t, e, "A", "2")
	light(t, e, "B", "2", "3")
	if got := told(t, e); !slices.Equal(got, []string{"b.set B: 1 → 3", "b.set A: 1 → 2"}) {
		t.Fatalf("%q", got)
	}
	if err := keep(e, ""); err != nil { // that with the least time left
		t.Error(err)
	}
	if _, err := e.Undo("2"); err != nil || all.get("A") != "2" || all.get("B") != "1" {
		t.Error(all.is, err)
	}
	// By itself, too.
	e.trialFor = 50 * time.Millisecond
	light(t, e, "A", "3")
	light(t, e, "B", "3")
	eventually(t, "both back", func() bool { return all.get("A") == "2" && all.get("B") == "1" })
	// One that fails halfway goes back at once.
	if _, err := e.Do("b.set", map[string]any{"lamp": "A", "to": "ultraviolet"}); err == nil || all.get("A") != "2" {
		t.Error(all.is, err)
	}
}

func TestATrialIsTakenBackWhenAtmosdEnds(t *testing.T) {
	b := &box{value: 20.0}
	dir := t.TempDir()
	store := history(t, dir)
	e := NewEngine([]Metric{b.level(true).metric()}, t.TempDir(), store)
	change(t, e, "a.level", 40.0)
	e.EndTrials()
	if b.get() != 20.0 {
		t.Errorf("left at %v", b.get())
	}
	// Or when it begins again, if it had no time to.
	change(t, e, "a.level", 40.0)
	e.journal.trials()[0].timer.Stop()
	if err := store.Close(); err != nil {
		t.Fatal(err)
	}
	next := NewEngine([]Metric{b.level(true).metric()}, t.TempDir(), history(t, dir))
	if on := marked(t, next, "until", nil); len(on) != 1 {
		t.Errorf("not asked about again: %v", told(t, next))
	}
	next.EndTrials()
	if b.get() != 20.0 {
		t.Errorf("left at %v", b.get())
	}
}

// Whoever says to keep it when its time is over hears that it is too late, and not that it stays.
func TestWhatIsBeingUndoneCannotBeKept(t *testing.T) {
	b := &box{value: 20.0, late: 100 * time.Millisecond}
	e := running(t, nil, b.level(true))
	change(t, e, "a.level", 40.0)
	eventually(t, "it goes back", func() bool { b.mu.Lock(); defer b.mu.Unlock(); return b.wrote == 2 })
	if done, err := e.Keep(""); err == nil {
		t.Errorf("it says that it stays: %v", done)
	}
	if b.get() != 20.0 {
		t.Errorf("it is %v", b.get())
	}
}
