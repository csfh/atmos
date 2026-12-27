package metric

import (
	"errors"
	"sync/atomic"
	"testing"
	"time"
)

// While what plays sound is started again there are no speakers. Nobody is told so before it is over, and then only if
// it is still true.
func TestWhatAnActionTakesApartStaysAsItWas(t *testing.T) {
	var gone atomic.Bool
	volume := toggle1
	volume.Name, volume.When = "sound.playing", Every(5*time.Millisecond)
	volume.Read = single(func(*Host) (bool, error) {
		if gone.Load() {
			return false, Absent("no speakers")
		}
		return true, nil
	})
	other := toggle1
	other.Name, other.When, other.Read = "other", volume.When, volume.Read
	e := NewEngine([]Metric{volume, other}, "", nil)
	ctx := t.Context()
	go e.Run(ctx)
	told := make(chan Reading, 1000)
	cancel, err := e.Watch([]string{"sound.playing", "other"}, func(r Reading) { told <- r })
	if err != nil {
		t.Fatal(err)
	}
	defer cancel()
	until := func(name string, state State) {
		t.Helper()
		for late := time.After(5 * time.Second); ; {
			select {
			case r := <-told:
				if r.Name == "sound.playing" && r.State == Stale && name == "other" {
					t.Fatal("it says that there is no sound while that is started again")
				}
				if r.Name == name && r.State == state {
					return
				}
			case <-late:
				t.Fatalf("%s was never %s", name, state)
			}
		}
	}
	until("sound.playing", OK)
	until("other", OK)
	restart := Action{Name: "sound.restart", Unsettles: "sound.", Run: func(*Host, Args) (string, error) {
		gone.Store(true)
		until("other", Stale)
		return "", errors.New("it is still gone")
	}}
	if _, err := e.run(restart, nil, nil); err == nil {
		t.Error("it didn't fail")
	}
	until("sound.playing", Stale)
}

func TestTheLastReadingIsKeptForLater(t *testing.T) {
	m := toggle1
	m.Read = single(func(*Host) (bool, error) { return true, nil })
	e := NewEngine([]Metric{m}, "", nil)
	ctx := t.Context()
	go e.Run(ctx)
	if last, ok := e.Last(m.Name); ok {
		t.Errorf("there is one already: %v", last)
	}
	if _, err := e.Get(ctx, []string{m.Name}); err != nil {
		t.Fatal(err)
	}
	if last, ok := e.Last(m.Name); !ok || last.Values[""] != true {
		t.Errorf("the last one is %v", last)
	}
}
