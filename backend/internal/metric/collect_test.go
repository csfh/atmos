package metric

import (
	"context"
	"math"
	"strings"
	"sync"
	"sync/atomic"
	"testing"
	"time"
)

// A reading that began before a change must not put the old value back in the window.
func TestAReadingFromBeforeAChangeIsDropped(t *testing.T) {
	var value atomic.Bool
	reads := make(chan chan struct{}, 1)
	slow := Toggle{
		Name: "a.slow", On: Every(time.Hour), Keep: NoHistory,
		Read: func(*Host) (bool, error) {
			v := value.Load()
			select {
			case release := <-reads:
				<-release
			default:
			}
			return v, nil
		},
		Write: func(_ *Host, on bool) error { value.Store(on); return nil },
	}
	release := make(chan struct{})
	reads <- release
	e := running(t, nil, slow)
	var mu sync.Mutex
	var seen []any
	stop, err := e.Watch([]string{"a.slow"}, func(r Reading) {
		if r.State == OK {
			mu.Lock()
			seen = append(seen, r.Values[""])
			mu.Unlock()
		}
	})
	if err != nil {
		t.Fatal(err)
	}
	defer stop()
	eventually(t, "the slow reading began", func() bool { return len(reads) == 0 })
	if err := put(e, "a.slow", true); err != nil {
		t.Fatal(err)
	}
	close(release)
	count := func() int { mu.Lock(); defer mu.Unlock(); return len(seen) }
	eventually(t, "read again", func() bool { return count() >= 2 })
	mu.Lock()
	defer mu.Unlock()
	for _, v := range seen {
		if v != true {
			t.Fatalf("the window saw %v", seen)
		}
	}
}

func TestBadCallbacksAreReportedAndDoNotSpread(t *testing.T) {
	release := make(chan struct{})
	var once sync.Once
	defer once.Do(func() { close(release) })
	fast := func(name string, read func(*Host) (float64, error)) Metric {
		return Metric{Name: name, Unit: Count, When: Every(10 * time.Millisecond), Read: One(read)}
	}
	e := engine(t, 50*time.Millisecond,
		fast("it.crashes", func(*Host) (float64, error) { panic("boom") }),
		fast("it.nans", func(*Host) (float64, error) { return math.NaN(), nil }),
		fast("it.hangs", func(*Host) (float64, error) { <-release; return 1, nil }),
		fast("it.works", func(*Host) (float64, error) { return 1, nil }))
	ctx, cancel := context.WithTimeout(context.Background(), 5*time.Second)
	defer cancel()
	got, err := e.Get(ctx, []string{"it.crashes", "it.nans", "it.hangs", "it.works"})
	if err != nil {
		t.Fatal(err)
	}
	for i, want := range []string{"failed boom", "failed NaN", "failed no answer", "ok"} {
		state, reason, _ := strings.Cut(want, " ")
		if string(got[i].State) != state || !strings.Contains(got[i].Reason, reason) {
			t.Errorf("want %s, got %+v", want, got[i])
		}
	}
	// A callback that answers late is asked again.
	readings := make(chan Reading, 1000)
	stop, _ := e.Watch([]string{"it.hangs"}, func(r Reading) { readings <- r })
	defer stop()
	until(t, readings, Failed)
	once.Do(func() { close(release) })
	until(t, readings, OK)
}
