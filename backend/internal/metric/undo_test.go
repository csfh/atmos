package metric

import (
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

// lamps are several of the same, which an action changes one of.
type lamps struct {
	mu sync.Mutex
	is map[string]string
}

func (l *lamps) get(name string) string { l.mu.Lock(); defer l.mu.Unlock(); return l.is[name] }

// offer adds b.set for them, until the test ends.
func (l *lamps) offer(t *testing.T, try bool) {
	t.Helper()
	Offer(Action{
		Name: "b.set", Takes: []Column{TextColumn("lamp"), TextColumn("to")},
		Run: func(_ *Host, a Args) (string, error) {
			if a.Text("to") == "ultraviolet" {
				return "", errors.New("no such color")
			}
			l.mu.Lock()
			defer l.mu.Unlock()
			l.is[a.Text("lamp")] = a.Text("to")
			return "", nil
		},
		Changes: func(_ *Host, a Args) (Effect, error) {
			was := l.get(a.Text("lamp"))
			return Effect{Of: a.Text("lamp"), Was: was, Now: a.Text("to"), Undo: Back("b.set", a.With("to", was)), Trial: try}, nil
		},
	})
	t.Cleanup(func() { delete(actions, "b.set") })
}

func history(t *testing.T, dir string) *Store {
	t.Helper()
	s, err := OpenStore(dir, nil)
	if err != nil {
		t.Fatal(err)
	}
	return s
}

// apart has what was changed so far be long ago, so that the next change is one of its own.
func apart(e *Engine) {
	e.journal.mu.Lock()
	defer e.journal.mu.Unlock()
	for _, c := range e.journal.all {
		c.At -= time.Minute.Milliseconds()
	}
}

func change(t *testing.T, e *Engine, name string, values ...any) {
	t.Helper()
	for _, v := range values {
		apart(e)
		if err := put(e, name, v); err != nil {
			t.Fatal(err)
		}
	}
}

func light(t *testing.T, e *Engine, lamp string, colors ...string) {
	t.Helper()
	for _, to := range colors {
		apart(e)
		if _, err := e.Do("b.set", map[string]any{"lamp": lamp, "to": to}); err != nil {
			t.Fatal(err)
		}
	}
}

// marked are the ids of the rows with something in a column.
func marked(t *testing.T, e *Engine, column string, is any) []string {
	t.Helper()
	rows, err := e.host(time.Now()).Journal()
	if err != nil {
		t.Fatal(err)
	}
	ids := []string{}
	for _, row := range rows {
		if row[column] == is {
			ids = append(ids, row["id"].(string))
		}
	}
	return ids
}

func TestUndoAndRedoGoThroughWhatWasChanged(t *testing.T) {
	b := &box{value: 5.0}
	hall := &lamps{is: map[string]string{"Hall": "red"}}
	hall.offer(t, false)
	e := running(t, nil, b.level(false))
	change(t, e, "a.level", 10.0, 20.0)
	light(t, e, "Hall", "blue")
	now := func() string { return fmt.Sprint(b.get(), " ", hall.get("Hall")) }
	step := func(forth bool, want string) {
		t.Helper()
		turn := map[bool]func(string) (Done, error){true: e.Redo, false: e.Undo}[forth]
		if done, err := turn(""); err != nil || now() != want || (done.Change["undone"] == nil) != forth {
			t.Fatalf("it is %s, want %s: %v %v", now(), want, done, err)
		}
	}
	step(false, "20 red")
	step(false, "10 red")
	step(true, "20 red")
	step(true, "20 blue")
	_, err := e.Redo("")
	wants(t, err, "nothing to redo")
	for _, want := range []string{"20 red", "10 red", "5 red"} {
		step(false, want)
	}
	_, err = e.Undo("")
	wants(t, err, "nothing to undo")
	if got := told(t, e); !slices.Equal(got, []string{"b.set Hall: red → blue (undone)", "a.level: 10 → 20 (undone)", "a.level: 5 → 10 (undone)"}) {
		t.Errorf("%q", got)
	}
	if undo, redo := marked(t, e, "next", "undo"), marked(t, e, "next", "redo"); len(undo) != 0 || !slices.Equal(redo, []string{"1"}) {
		t.Errorf("next are %v and %v", undo, redo)
	}
	// Something new is the end of what could be made again.
	step(true, "10 red")
	light(t, e, "Hall", "white")
	_, err = e.Redo("")
	wants(t, err, "nothing to redo")
	_, err = e.Redo("2")
	wants(t, err, "something else was changed since")
}

func TestAnyChangeIsUndoneByItself(t *testing.T) {
	b := &box{value: 5.0}
	all := &lamps{is: map[string]string{"Hall": "red", "Desk": "red"}}
	all.offer(t, false)
	e := running(t, nil, b.level(false))
	light(t, e, "Hall", "blue")
	light(t, e, "Desk", "green")
	light(t, e, "Hall", "white")
	change(t, e, "a.level", 10.0)
	// Of the same thing the last one goes first.
	if got := marked(t, e, "undo", true); !slices.Equal(got, []string{"4", "3", "2"}) {
		t.Fatalf("can be undone: %v", got)
	}
	undo := func(id, want string) {
		t.Helper()
		_, err := e.Undo(id)
		if want == "" && err != nil {
			t.Error(id, err)
		} else if want != "" {
			wants(t, err, want)
		}
	}
	undo("1", "undo that first")
	undo("99", "no such change")
	undo("x", "no such change")
	undo("2", "")
	undo("2", "already undone")
	undo("3", "")
	undo("1", "")
	if all.get("Hall") != "red" || all.get("Desk") != "red" || b.get() != 10.0 {
		t.Error(all.is, b.get())
	}
	if _, err := e.Redo("4"); err == nil {
		t.Error("what still stands was made again")
	}
}

// What was set elsewhere meanwhile is no reason to refuse: who undoes a change wants it as it was before.
func TestUndoPutsBackWhatWasThere(t *testing.T) {
	b := &box{value: 5.0}
	e := running(t, nil, b.level(false))
	change(t, e, "a.level", 10.0)
	_ = b.set(40.0)
	if _, err := e.Undo(""); err != nil || b.get() != 5.0 {
		t.Error(b.get(), err)
	}
	if _, err := e.Redo(""); err != nil || b.get() != 10.0 {
		t.Error(b.get(), err)
	}
	// One that fails is still there to undo.
	b.stuck = true
	if _, err := e.Undo(""); err == nil {
		t.Error("it says that it was undone")
	}
	b.stuck = false
	if _, err := e.Undo(""); err != nil || b.get() != 5.0 {
		t.Error(b.get(), err)
	}
}

// What somebody wrote by hand can be further than a slider goes, or nothing that could be typed. Undoing a change
// brings it back all the same, also by itself.
func TestWhatCouldNotBeSetIsPutBack(t *testing.T) {
	far, plan, day := &box{value: 160.0}, &box{value: "my own"}, &box{value: "friday"}
	all := []Definition{
		far.level(true),
		Text{
			Name: "a.plan", On: Every(time.Hour), Keep: NoHistory,
			Read: func(*Host) (string, error) { return plan.get().(string), nil },
			Check: func(s string) error {
				if strings.Contains(s, " ") {
					return errors.New("one word only")
				}
				return nil
			},
			Write: func(_ *Host, s string) error { return plan.set(s) },
		},
		Choice{
			Name: "a.day", Options: []string{"monday", "sunday"}, Others: true, On: Every(time.Hour), Keep: NoHistory,
			Read:  func(*Host) (string, error) { return day.get().(string), nil },
			Write: func(_ *Host, s string) error { return day.set(s) },
		},
	}
	e := running(t, history(t, t.TempDir()), all...)
	for _, c := range []struct {
		name    string
		of      *box
		was, to any
		why     string
	}{{"a.plan", plan, "my own", "other", "one word only"}, {"a.day", day, "friday", "monday", "not one of the options"}} {
		wants(t, put(e, c.name, c.was), c.why)
		change(t, e, c.name, c.to)
		if _, err := e.Undo(""); err != nil || c.of.get() != c.was {
			t.Errorf("%s is %v after undoing: %v", c.name, c.of.get(), err)
		}
		if _, err := e.Redo(""); err != nil || c.of.get() != c.to {
			t.Errorf("%s is %v after redoing: %v", c.name, c.of.get(), err)
		}
	}
	wants(t, put(e, "a.level", 160.0), "from 0 to 100")
	change(t, e, "a.level", 20.0)
	eventually(t, "the trial ends where it began", func() bool { return far.get() == 160.0 })
}

// A slider that is dragged, or a switch that is flipped back.
func TestChangesThatFollowAtOnceAreOne(t *testing.T) {
	b := &box{value: 5.0}
	all := &lamps{is: map[string]string{"Hall": "red", "Desk": "red"}}
	all.offer(t, false)
	e := running(t, nil, b.level(false))
	for _, v := range []float64{10, 20, 30} {
		if err := put(e, "a.level", v); err != nil {
			t.Fatal(err)
		}
	}
	paint := func(lamp, to string) Done {
		t.Helper()
		done, err := e.Do("b.set", map[string]any{"lamp": lamp, "to": to})
		if err != nil {
			t.Fatal(err)
		}
		return done
	}
	paint("Hall", "blue")
	paint("Hall", "white")
	paint("Desk", "blue")
	if got := told(t, e); !slices.Equal(got, []string{"b.set Desk: red → blue", "b.set Hall: red → white", "a.level: 5 → 30"}) {
		t.Fatalf("%q", got)
	}
	if done := paint("Desk", "red"); done.Change != nil {
		t.Errorf("nothing is another way, but %v", done)
	}
	if done := paint("Hall", "white"); done.Change != nil {
		t.Errorf("nothing changed, but %v", done)
	}
	for range 2 {
		if _, err := e.Undo(""); err != nil {
			t.Fatal(err)
		}
	}
	if b.get() != 5.0 || all.get("Hall") != "red" {
		t.Error(b.get(), all.is)
	}
}

// What changed can depend on both ends, which are those of all that followed each other at once.
func TestAChangeIsToldByBothItsEnds(t *testing.T) {
	all := &lamps{is: map[string]string{"Hall": "red dim"}}
	all.offer(t, false)
	b := actions["b.set"]
	b.Between = func(was, now string, words Words) Words {
		color, from, _ := strings.Cut(was, " ")
		if other, to, _ := strings.Cut(now, " "); other == color {
			return Words{"Brightness", from, to}
		}
		return words
	}
	actions["b.set"] = b
	e := running(t, nil)
	paint := func(to, what, was, now string) {
		t.Helper()
		done, err := e.Do("b.set", map[string]any{"lamp": "Hall", "to": to})
		if row := done.Change; err != nil || row.Text("what") != what || row.Text("was_called") != was || row.Text("now_called") != now {
			t.Errorf("%s: %v, %v", to, row, err)
		}
	}
	paint("blue dim", "", "", "")
	paint("red bright", "Brightness", "dim", "bright")
	apart(e)
	paint("blue bright", "", "", "")
}

// A profile is one change, whatever is in it. A theme brings a wallpaper that nobody asked for.
func TestManySettingsAreUndoneTogether(t *testing.T) {
	theme, wall, other := &box{value: 5.0}, &box{value: 50.0}, &box{value: 5.0}
	level := func(name string, b *box, write func(float64) error) Definition {
		return Level{
			Name: name, Unit: Percent, Max: 100, Step: 5, On: Every(time.Hour), Keep: NoHistory,
			Read:  func(*Host) (float64, error) { return b.get().(float64), nil },
			Write: func(_ *Host, v float64) error { return write(v) },
		}
	}
	e := running(t, nil,
		level("a.theme", theme, func(v float64) error { return errors.Join(theme.set(v), wall.set(v)) }),
		level("a.wall", wall, func(v float64) error { return wall.set(v) }),
		level("a.other", other, func(v float64) error { return other.set(v) }),
	)
	var after error
	Offer(Action{
		Name: "b.use",
		Changes: func(*Host, Args) (Effect, error) {
			return Effect{Of: "Evening", Settings: []string{"a.theme", "a.wall", "a.other"}}, nil
		},
		Run: func(h *Host, _ Args) (string, error) { return "", errors.Join(h.Change("a.theme", 10.0), after) },
	})
	defer delete(actions, "b.use")
	done, err := e.Do("b.use", nil)
	if err != nil || fmt.Sprint(done.Change["settings"]) != "[a.theme a.wall]" || len(told(t, e)) != 1 {
		t.Fatalf("%v %v %q", done, err, told(t, e))
	}
	if _, err := e.Undo(""); err != nil || theme.get() != 5.0 || wall.get() != 50.0 {
		t.Error(theme.get(), wall.get(), err)
	}
	if _, err := e.Redo(""); err != nil || theme.get() != 10.0 || wall.get() != 10.0 {
		t.Error(theme.get(), wall.get(), err)
	}
	// What can't be is said, and the rest goes back.
	wall.stuck = true
	if done, err := e.Undo(""); err != nil || !slices.Equal(done.Missed[0].Names, []string{"a.wall"}) || theme.get() != 5.0 {
		t.Error(done, theme.get(), err)
	}
	if done, err := e.Do("b.use", nil); err != nil || fmt.Sprint(done.Change["settings"]) != "[a.theme]" {
		t.Error(done, err)
	}
	// What was changed before it failed can be undone as well.
	if _, err := e.Undo(""); err != nil {
		t.Fatal(err)
	}
	after = errors.New("no more")
	if _, err := e.Do("b.use", nil); err == nil || theme.get() != 10.0 {
		t.Fatal(theme.get(), err)
	}
	if _, err := e.Undo(""); err != nil || theme.get() != 5.0 {
		t.Error(theme.get(), err)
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

// Somebody may set the same thing, from another window or the command line, just as it is being undone. Whatever comes
// first, the machine is as the list of changes says.
func TestWhatIsSetWhileUndoingIsNotOverwritten(t *testing.T) {
	b := &box{value: 20.0, late: 5 * time.Millisecond}
	e := running(t, nil, b.level(false))
	for range 20 {
		change(t, e, "a.level", 40.0)
		var both sync.WaitGroup
		both.Go(func() { _, _ = e.Undo("") })
		both.Go(func() { change(t, e, "a.level", 60.0) })
		both.Wait()
		rows, err := e.host(time.Now()).Journal()
		if err != nil {
			t.Fatal(err)
		}
		want := 20.0
		for _, row := range rows {
			if row["undone"] != true {
				want, _ = strconv.ParseFloat(row["now"].(string), 64)
				break
			}
		}
		if got := b.get(); got != want {
			t.Fatalf("it is %v, and the list says %v: %v", got, want, rows)
		}
		for err == nil {
			_, err = e.Undo("")
		}
		if b.get() != 20.0 {
			t.Fatalf("undoing all leads to %v", b.get())
		}
	}
}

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

// Where nobody could say how it was there is no way back, and none is made up.
func TestAFormerValueThatCantBeReadIsNotMadeUp(t *testing.T) {
	b := &box{value: 20.0}
	level := b.level(true).(Level)
	read := level.Read
	level.Read = func(h *Host) (float64, error) {
		if b.get() == 20.0 {
			return 0, errors.New("nothing to see")
		}
		return read(h)
	}
	e := running(t, nil, level)
	done, err := e.Set("a.level", 40.0)
	if err != nil || done.Change == nil {
		t.Fatalf("%v %v", done.Change, err)
	}
	for _, column := range []string{"was", "undo", "until"} {
		if says, there := done.Change[column]; there && says != false {
			t.Errorf("%s: %v", column, says)
		}
	}
	if _, err := e.Undo(done.Change["id"].(string)); err == nil || b.get() != 40.0 {
		t.Errorf("undone to %v: %v", b.get(), err)
	}
}

// While an action changes several settings nobody else does, or what it leaves to undo would be of both.
func TestAnActionHoldsTheSettingsThatItChanges(t *testing.T) {
	b := &box{value: 20.0}
	e := running(t, nil, b.level(false))
	begun, set := make(chan struct{}), make(chan error, 1)
	Offer(Action{
		Name:    "a.profile",
		Changes: func(*Host, Args) (Effect, error) { return Effect{Of: "Night", Settings: []string{"a.level"}}, nil },
		Run: func(h *Host, _ Args) (string, error) {
			close(begun)
			time.Sleep(50 * time.Millisecond)
			return "", h.Change("a.level", 40.0)
		},
	})
	t.Cleanup(func() { delete(actions, "a.profile") })
	go func() { <-begun; set <- put(e, "a.level", 60.0) }()
	done, err := e.Do("a.profile", nil)
	if err != nil {
		t.Fatal(err)
	}
	if err := <-set; err != nil {
		t.Fatal(err)
	}
	if _, err := e.Undo(done.Change.Text("id")); err != nil || b.get() != 20.0 {
		t.Errorf("undoing the profile leads to %v: %v", b.get(), err)
	}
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

func TestTheJournalOutlivesAtmosd(t *testing.T) {
	b := &box{value: 5.0}
	dir := t.TempDir()
	store := history(t, dir)
	e := running(t, store, b.level(false))
	secret := map[string]string{"KEY": "old"}
	Offer(Action{
		Name: "b.keep", Takes: []Column{TextColumn("to")},
		Changes: func(*Host, Args) (Effect, error) {
			return Effect{Of: "KEY", Undo: Back("b.keep", Args{"to": secret["KEY"]}), Secret: true}, nil
		},
		Run: func(_ *Host, a Args) (string, error) { secret["KEY"] = a.Text("to"); return "", nil },
	})
	defer delete(actions, "b.keep")
	change(t, e, "a.level", 10.0, 20.0)
	if _, err := e.Undo(""); err != nil {
		t.Fatal(err)
	}
	if _, err := e.Do("b.keep", map[string]any{"to": "swordfish"}); err != nil {
		t.Fatal(err)
	}
	var written int
	if err := store.db.QueryRow(`select count(*) from journal where change like '%swordfish%' or change like '%old%'`).Scan(&written); err != nil || written != 0 {
		t.Errorf("a secret is on disk: %d %v", written, err)
	}
	if rows, err := e.host(time.Now()).Journal(); err != nil || strings.Contains(fmt.Sprint(rows), "swordfish") {
		t.Errorf("a secret is in the list: %v %v", rows, err)
	}
	// Here it can still be undone.
	if _, err := e.Undo(""); err != nil || secret["KEY"] != "old" {
		t.Error(secret, err)
	}
	if _, err := e.Redo(""); err != nil {
		t.Error(err)
	}
	if err := store.Close(); err != nil {
		t.Fatal(err)
	}
	e = running(t, history(t, dir), b.level(false))
	if got := told(t, e); !slices.Equal(got, []string{"b.keep KEY", "a.level: 10 → 20 (undone)", "a.level: 5 → 10"}) {
		t.Errorf("%q", got)
	}
	if _, err := e.Undo(""); err != nil || b.get() != 5.0 {
		t.Error(b.get(), err)
	}
}

func TestALongJournalKnowsHowThingsWereAtFirst(t *testing.T) {
	b := &box{value: 0.0}
	all := &lamps{is: map[string]string{"Hall": "red"}}
	all.offer(t, false)
	level := b.level(false).(Level)
	level.Max, level.Step = 10_000, 1
	dir := t.TempDir()
	store := history(t, dir)
	e := running(t, store, level)
	light(t, e, "Hall", "blue")
	for i := range journalLimit + 10 {
		change(t, e, "a.level", float64(i+1))
	}
	e.journal.mu.Lock()
	defer e.journal.mu.Unlock()
	kept := e.journal.all
	if n := len(kept); n > journalLimit+2 || kept[0].Of != "Hall" || *kept[1].Was != "0" || *kept[n-1].Now != "510" {
		t.Errorf("%d are kept, from %v", n, kept[0])
	}
	if saved := store.journal(); len(saved) != len(kept) {
		t.Errorf("%d are on disk, and %d here", len(saved), len(kept))
	}
}

// Atmos 0.4 had a log that was only text.
func TestTheOldLogIsTakenOver(t *testing.T) {
	dir := t.TempDir()
	old := history(t, dir)
	for _, q := range []string{
		`create table log(id integer primary key, at int, name text, was, now, back text, undone int)`,
		`create table names(name text, value text, label text, primary key(name, value)) without rowid`,
		`insert into log(id, at, name, was, now, back, undone) values (1, 1, 'a.level', '5', '10', null, null),
			(2, 2, 'a.level', '10', '20', null, 3), (3, 3, 'a.level', '20', '10', null, 3),
			(4, 4, 'b.set', null, 'Hall: red → blue', '{"lamp":"Hall","to":"red"}', null), (5, 5, 'b.add', null, 'Something', null, null),
			(6, 6, 'b.set', null, 'Desk: taken back', null, null), (7, 7, 'b.on', null, 'Mail: On', null, null)`,
		`insert into names values ('a.level', '5', 'Five')`,
	} {
		if _, err := old.db.Exec(q); err != nil {
			t.Fatal(err)
		}
	}
	if err := old.Close(); err != nil {
		t.Fatal(err)
	}
	b := &box{value: 10.0}
	hall := &lamps{is: map[string]string{"Hall": "blue"}}
	hall.offer(t, false)
	level := b.level(false).metric()
	store, err := OpenStore(dir, []Metric{level})
	if err != nil {
		t.Fatal(err)
	}
	e := running(t, store, b.level(false))
	want := []string{"b.on Mail: Off → On", "b.add Something", "b.set Hall: red → blue", "a.level: 10 → 20 (undone)", "a.level: 5 → 10"}
	if got := told(t, e); !slices.Equal(got, want) {
		t.Errorf("%q", got)
	}
	if got := marked(t, e, "was_called", "Five"); !slices.Equal(got, []string{"1"}) {
		t.Errorf("called: %v", got)
	}
	for range 2 {
		if _, err := e.Undo(""); err != nil {
			t.Fatal(err)
		}
	}
	if b.get() != 5.0 || hall.get("Hall") != "red" {
		t.Error(b.get(), hall.is)
	}
	_, err = e.Undo("5")
	wants(t, err, "can't be undone")
}

func keep(e *Engine, id string) error {
	_, err := e.Keep(id)
	return err
}
