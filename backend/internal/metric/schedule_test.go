package metric

import (
	"errors"
	"os"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"sync/atomic"
	"testing"
	"time"
)

func TestReadsOnlyWhileWatchedAndStartsOver(t *testing.T) {
	var reads atomic.Int64
	m := Metric{Name: "a.b", Unit: Percent, When: Every(10 * time.Millisecond), Read: Share(func(*Host) (map[string]Counter, error) {
		n := float64(reads.Add(1))
		return map[string]Counter{"": {n, 2 * n}}, nil
	})}
	e := engine(t, time.Second, m)
	time.Sleep(50 * time.Millisecond)
	if n := reads.Load(); n != 0 {
		t.Fatalf("read %d times with nobody watching", n)
	}
	for range 2 {
		readings := make(chan Reading, 1000)
		cancel, err := e.Watch([]string{"a.b"}, func(r Reading) { readings <- r })
		if err != nil {
			t.Fatal(err)
		}
		if first := <-readings; first.State != Pending {
			t.Fatalf("watching began with %+v", first)
		}
		if r := until(t, readings, OK); r.Values[""] != 50.0 {
			t.Fatalf("got %+v", r)
		}
		cancel()
		time.Sleep(30 * time.Millisecond)
		n := reads.Load()
		time.Sleep(50 * time.Millisecond)
		if reads.Load() != n {
			t.Fatal("still reading after the last watcher left")
		}
	}
	if _, err := e.Watch([]string{"no.such"}, func(Reading) {}); err == nil {
		t.Fatal("watched an unknown metric")
	}
}

func TestRefreshReadsWhatIsOldAndCheap(t *testing.T) {
	reads := map[string]*atomic.Int64{}
	counted := func(name string, every time.Duration) Metric {
		n := &atomic.Int64{}
		reads[name] = n
		return Metric{Name: name, Kind: KindFact, Unit: Count, When: Every(every), Read: One(func(*Host) (float64, error) {
			return float64(n.Add(1)), nil
		})}
	}
	e := engine(t, time.Second, counted("a.slow", time.Minute), counted("a.costly", time.Hour))
	names := []string{"a.slow", "a.costly"}
	cancel, err := e.Watch(names, func(Reading) {})
	if err != nil {
		t.Fatal(err)
	}
	defer cancel()
	refreshed := func(slow int64) {
		t.Helper()
		time.Sleep(50 * time.Millisecond)
		e.Refresh()
		time.Sleep(50 * time.Millisecond)
		if s, c := reads["a.slow"].Load(), reads["a.costly"].Load(); s != slow || c != 1 {
			t.Fatalf("read %d and %d times, not %d and 1", s, c, slow)
		}
	}
	refreshed(1) // both were read just now
	e.mu.Lock()
	for _, name := range names {
		e.slots[name].began = time.Now().Add(-fresh)
	}
	e.mu.Unlock()
	refreshed(2)
	refreshed(2)
}

func TestAPathThatChangedIsReadOnceItRests(t *testing.T) {
	dir := t.TempDir()
	var reads atomic.Int64
	e := NewEngine([]Metric{{
		Name: "a.b", Unit: Count, When: Every(time.Hour), Follows: dir,
		Read: One(func(*Host) (float64, error) { return float64(reads.Add(1)), nil }),
	}}, "", nil)
	e.glance = 100 * time.Millisecond
	ctx := t.Context()
	go e.Run(ctx)
	cancel, err := e.Watch([]string{"a.b"}, func(Reading) {})
	if err != nil {
		t.Fatal(err)
	}
	defer cancel()
	time.Sleep(250 * time.Millisecond)
	if n := reads.Load(); n != 1 {
		t.Fatalf("read %d times with nothing changed", n)
	}
	for i := range 20 { // half a second without rest
		if err := os.Mkdir(filepath.Join(dir, strconv.Itoa(i)), 0o755); err != nil {
			t.Fatal(err)
		}
		time.Sleep(25 * time.Millisecond)
	}
	if n := reads.Load(); n != 1 {
		t.Fatalf("read %d times while it was changing", n)
	}
	time.Sleep(500 * time.Millisecond)
	if n := reads.Load(); n != 2 {
		t.Fatalf("read %d times, not once more at the end", n)
	}
}

func TestNextDueKeepsTheBeat(t *testing.T) {
	base := time.Unix(1000, 0)
	for offset, want := range map[time.Duration]time.Duration{0: time.Second, 200 * time.Millisecond: time.Second, 700 * time.Millisecond: 2 * time.Second} {
		if got := nextDue(base.Add(offset), time.Second); !got.Equal(base.Add(want)) {
			t.Errorf("at +%v the next is %v", offset, got.Sub(base))
		}
	}
}

// What goes wrong once and is soon read again is no problem yet. What waits longer for its clock, or
// goes wrong again, is.
func TestOneFailureIsNoProblemYet(t *testing.T) {
	often, rarely := Metric{Name: "a.often", When: Every(time.Second)}, Metric{Name: "a.rarely", When: Every(time.Hour)}
	slowly := Metric{Name: "a.slowly", When: Every(30 * time.Second)}
	signals := Metric{Name: "a.signals", When: Log}
	e := NewEngine([]Metric{often, rarely, signals, slowly}, "", nil)
	at := time.Now()
	round := func(err error) string {
		at = at.Add(time.Second)
		var told []string
		for _, s := range e.slots {
			e.finish(s, at, outcome{err: err}, true)
		}
		rows := e.host(at).Unread()
		for _, row := range rows {
			told = append(told, row["name"].(string))
		}
		slices.Sort(told)
		return strings.Join(told, " ")
	}
	for _, m := range []Metric{often, rarely, signals, slowly} {
		w := &watcher{deliver: func(Reading) {}}
		e.slots[m.Name] = &slot{metric: m, watchers: map[*watcher]struct{}{w: {}}}
	}
	wrong := errors.New("no answer within 2s")
	for i, step := range []struct {
		err  error
		want string
	}{
		{nil, ""}, {wrong, "a.slowly"}, {nil, ""}, {wrong, "a.slowly"}, {wrong, "a.often a.rarely a.signals a.slowly"},
		{wrong, "a.often a.rarely a.signals a.slowly"}, {nil, ""}, {Absent("none"), ""}, {Absent("none"), ""},
		{wrong, "a.slowly"},
	} {
		if got := round(step.err); got != step.want {
			t.Errorf("step %d tells of %q, not %q", i, got, step.want)
		}
	}
}

// A list that is read once an hour isn't gone for an hour because the network was down for a moment. As long
// as it stays down, it is asked for less and less.
func TestWhatIsReadRarelyIsTriedAgainSoon(t *testing.T) {
	hourly := Metric{Name: "a.hourly", When: Every(time.Hour)}
	e, wrong := NewEngine([]Metric{hourly}, "", nil), errors.New("no answer")
	s := &slot{metric: hourly, watchers: map[*watcher]struct{}{}}
	for i, step := range []struct {
		err  error
		want time.Duration
	}{
		{wrong, 5 * time.Second}, {wrong, 15 * time.Second}, {wrong, 45 * time.Second}, {wrong, 135 * time.Second},
		{wrong, 5 * time.Minute}, {wrong, 5 * time.Minute}, {nil, time.Hour}, {wrong, 5 * time.Second},
		// What the machine doesn't have won't be there in a moment.
		{Absent("none"), time.Hour},
	} {
		now := time.Now()
		s.due = now.Add(time.Hour)
		e.finish(s, now, outcome{err: step.err}, true)
		if got := s.due.Sub(now); got < step.want || got > step.want+time.Second {
			t.Errorf("step %d is read again in %v, not %v", i, got, step.want)
		}
	}
	for _, beat := range []time.Duration{time.Second, 15 * time.Second} {
		if _, soon := again(beat, 1); soon {
			t.Errorf("what is read every %v has its clock", beat)
		}
	}
}
