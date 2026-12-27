package metric

import (
	"errors"
	"math"
	"slices"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

func TestSetChangesAndReportsWhatTheMachineSays(t *testing.T) {
	store, err := OpenStore(t.TempDir(), nil)
	if err != nil {
		t.Fatal(err)
	}
	defer store.Close()
	b := &box{value: 20.0}
	e := running(t, store, b.level(false))
	var last atomic.Value
	stop, err := e.Watch([]string{"a.level"}, func(r Reading) { last.Store(r) })
	if err != nil {
		t.Fatal(err)
	}
	defer stop()
	if err := put(e, "a.level", 41.0); err != nil {
		t.Fatal(err)
	}
	if got := last.Load().(Reading); got.Values[""] != 40.0 || got.State != OK {
		t.Errorf("Set returned before the window heard: %+v", got)
	}
	if err := put(e, "a.level", 40.0); err != nil || b.wrote != 1 {
		t.Errorf("setting what it is already: %v, %d writes", err, b.wrote)
	}
	b.late = 60 * time.Millisecond
	if err := put(e, "a.level", 60.0); err != nil {
		t.Errorf("a slow machine: %v", err)
	}
	b.late, b.stuck = 0, true
	wants(t, put(e, "a.level", 80.0), "the change had no effect")

	if got := told(t, e); !slices.Equal(got, []string{"a.level: 20 → 60"}) {
		t.Errorf("changed: %q", got)
	}
}

// What somebody wrote themselves is offered only while it is in use. Undoing a change has to bring it back.
func TestWhatWasWrittenByHandComesBack(t *testing.T) {
	store, err := OpenStore(t.TempDir(), nil)
	if err != nil {
		t.Fatal(err)
	}
	var mu sync.Mutex
	at := "mine"
	choice := func(name string, others bool) Choice {
		return Choice{
			Name: name, On: Every(time.Hour), Keep: NoHistory, Others: others,
			Find: func(*Host) ([]Option, error) {
				mu.Lock()
				defer mu.Unlock()
				all := []Option{{Value: "a"}, {Value: "b"}}
				if at == "mine" {
					all = append(all, Option{Value: at})
				}
				return all, nil
			},
			Read:  func(*Host) (string, error) { mu.Lock(); defer mu.Unlock(); return at, nil },
			Write: func(_ *Host, to string) error { mu.Lock(); defer mu.Unlock(); at = to; return nil },
		}
	}
	e := running(t, store, choice("a.format", true), choice("a.device", false))
	for _, name := range []string{"a.format", "a.device"} {
		if err := put(e, name, "a"); err != nil {
			t.Fatal(err)
		}
		if name == "a.device" {
			wants(t, put(e, name, "mine"), "mine is no longer available")
		} else if err := put(e, name, "mine"); err != nil {
			t.Error(err)
		}
	}
	wants(t, put(e, "a.format", "another"), "another is not one of the choices")
}

// A lamp with three steps takes the nearest. That is a change, and it isn't what was asked for.
func TestSetTellsAnotherValueFromNone(t *testing.T) {
	store, err := OpenStore(t.TempDir(), nil)
	if err != nil {
		t.Fatal(err)
	}
	b := &box{value: 0.0}
	lamp := b.level(false).(Level)
	lamp.Write = func(_ *Host, v float64) error { return b.set(50 * math.Round(v/50)) }
	e := running(t, store, lamp)
	wants(t, put(e, "a.level", 60.0), "changed to a different value")
	wants(t, put(e, "a.level", 65.0), "the change had no effect")
	if got := told(t, e); !slices.Equal(got, []string{"a.level: 0 → 50"}) {
		t.Errorf("changed: %q", got)
	}
}

// What is typed can be written in another way. It is still what was asked for.
func TestATextIsSetAsTheMachineWritesIt(t *testing.T) {
	store, err := OpenStore(t.TempDir(), nil)
	if err != nil {
		t.Fatal(err)
	}
	b := &box{value: "/home/me/Videos"}
	folder := Text{
		Name: "a.folder", On: Every(time.Hour), Keep: NoHistory,
		Read:  func(*Host) (string, error) { return b.get().(string), nil },
		Form:  func(_ *Host, dir string) string { return strings.Replace(dir, "~", "/home/me", 1) },
		Write: func(_ *Host, dir string) error { return b.set(dir) },
	}
	e := running(t, store, folder)
	for range 2 {
		if err := put(e, "a.folder", "~/Clips"); err != nil {
			t.Fatal(err)
		}
	}
	if b.wrote != 1 {
		t.Errorf("written %d times", b.wrote)
	}
	if got := told(t, e); !slices.Equal(got, []string{"a.folder: /home/me/Videos → /home/me/Clips"}) {
		t.Errorf("changed: %q", got)
	}
}

func TestSetRefusesWhatDoesNotFit(t *testing.T) {
	b := &box{value: 20.0}
	fixed := Toggle{Name: "a.fixed", On: Every(time.Hour), Read: func(*Host) (bool, error) { return true, nil }, Keep: NoHistory}
	theme := Choice{
		Name: "a.theme", On: Every(time.Hour), Keep: NoHistory,
		Find: func(*Host) ([]Option, error) {
			return []Option{{Value: "x", Label: "X"}, {Value: "y", Label: "Y"}}, nil
		},
		Read:  func(*Host) (string, error) { return "x", nil },
		Write: func(*Host, string) error { return errors.New("no paint") },
	}
	host := Text{
		Name: "a.host", On: Every(time.Hour), Keep: NoHistory,
		Read:  func(*Host) (string, error) { return "x", nil },
		Check: func(string) error { return errors.New("bad name") },
		Write: func(*Host, string) error { panic("must not run") },
	}
	crash := Toggle{
		Name: "a.crash", On: Every(time.Hour), Keep: NoHistory,
		Read: func(*Host) (bool, error) { return false, nil }, Write: func(*Host, bool) error { panic("boom") },
	}
	e := running(t, nil, b.level(false), fixed, theme, host, crash)
	for _, c := range []struct {
		name  string
		value any
		want  string
	}{
		{"a.none", true, "unknown metric"}, {"a.fixed", false, "can't be changed"}, {"a.level", "5", "not a finite number"},
		{"a.level", 101.0, "must be from"}, {"a.theme", "z", "z is not one of the choices"}, {"a.theme", "y", "no paint"},
		{"a.host", "y", "bad name"}, {"a.host", "a\nb", "single line"}, {"a.crash", true, "crashed: boom"},
	} {
		wants(t, put(e, c.name, c.value), c.want)
	}
	if b.wrote != 0 {
		t.Errorf("%d writes got through", b.wrote)
	}
}
