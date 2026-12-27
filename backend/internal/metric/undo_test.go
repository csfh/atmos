package metric

import (
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"
	"sync"
	"testing"
	"time"
)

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
