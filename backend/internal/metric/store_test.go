package metric

import (
	"context"
	"os"
	"path/filepath"
	"sync/atomic"
	"testing"
	"time"
)

var (
	series1 = Timeseries{Name: "a.load", Unit: Count, Every: time.Second, Read: one(1),
		Keep: Record(10*time.Second, 24*time.Hour).ThenAverage(5*time.Minute, 30*24*time.Hour)}.metric()
	toggle1 = Toggle{Name: "a.on", On: Every(time.Second), Keep: 3, Read: func(*Host) (bool, error) { return true, nil }}.metric()
)

func open(t *testing.T, dir string, all ...Metric) *Store {
	t.Helper()
	s, err := OpenStore(dir, all)
	if err != nil {
		t.Fatal(err)
	}
	return s
}

func must(t *testing.T, err error) {
	t.Helper()
	if err != nil {
		t.Fatal(err)
	}
}

func reading(m Metric, at time.Time, v any) Reading {
	return Reading{Name: m.Name, State: OK, At: at.UnixMilli(), Values: Values{"": v}}
}

func TestATimeseriesIsAveragedKeptAndPruned(t *testing.T) {
	dir := t.TempDir()
	s := open(t, dir, series1)
	defer s.Close()
	// Two and a half days ending now, a reading every 5 s: 10 and 30, so each step averages 20.
	now := time.Now().Truncate(time.Hour)
	start := now.Add(-60 * time.Hour)
	spike := start.Add(7 * time.Hour)
	i := 0
	for at := start; at.Before(now); at = at.Add(5 * time.Second) {
		v := []float64{10, 30}[i%2]
		if at.Equal(spike) || at.Equal(spike.Add(5*time.Second)) {
			v = 99
		}
		s.add(series1, reading(series1, at, v))
		i++
	}
	must(t, s.Flush())
	must(t, s.Prune(now))
	must(t, s.Prune(now)) // doing it again changes nothing
	count := func(q string) (n int) {
		must(t, s.db.QueryRow(q).Scan(&n))
		return n
	}
	// The last step is still filling.
	if raw, rolled := count(`select count(*) from raw`), count(`select count(*) from rolled`); raw != 24*360-1 || rolled != 36*12 {
		t.Errorf("kept %d raw and %d averaged", raw, rolled)
	}
	if n := count(`select count(*) from rolled where n <> 30`); n != 0 {
		t.Errorf("%d averages are not of a whole bucket", n)
	}
	h, err := s.History("a.load", start, now, 60)
	must(t, err)
	points := h.Points[""]
	if h.StepMs != time.Hour.Milliseconds() || len(points) != 60 {
		t.Fatalf("%d points of %d ms", len(points), h.StepMs)
	}
	for i, p := range points {
		if i == 7 {
			if p[3] != 99 || p[1] < 20 || p[1] > 21 {
				t.Errorf("the hour with the spike is %v", p)
			}
		} else if p[1] != 20 || p[2] != 20 || p[3] != 20 {
			t.Errorf("hour %d is %v", i, p)
		}
	}
	must(t, s.Prune(now.Add(40*24*time.Hour)))
	if n := count(`select (select count(*) from raw) + (select count(*) from rolled)`); n != 0 {
		t.Errorf("%d rows outlived every limit", n)
	}
	for path, want := range map[string]os.FileMode{dir + "/history.db": 0o600, dir + "/history.db-wal": 0o600} {
		if info, err := os.Stat(path); err != nil || info.Mode().Perm() != want {
			t.Errorf("%s: %v, %v", path, info, err)
		}
	}
}

func TestChangesSurviveARestartAndOnlyTheLastAreKept(t *testing.T) {
	dir := t.TempDir()
	base := time.Now().Add(-time.Hour)
	s := open(t, dir, toggle1, series1)
	s.add(toggle1, reading(toggle1, base, true))
	s.add(toggle1, reading(toggle1, base.Add(time.Millisecond), true))
	s.add(toggle1, reading(toggle1, base.Add(2*time.Millisecond), false)) // within the same second
	must(t, s.Close())

	s = open(t, dir, toggle1, series1)
	s.add(toggle1, reading(toggle1, base.Add(time.Minute), false)) // still false: no change
	h, err := s.History("a.on", base, time.Now(), 1)
	must(t, err)
	if c := h.Changes[""]; len(c) != 2 || c[0].Value != true || c[1].Value != false {
		t.Fatalf("got %v", c)
	}
	for i := range 6 {
		s.add(toggle1, reading(toggle1, base.Add(time.Duration(i+2)*time.Minute), i%2 == 0))
	}
	must(t, s.Flush())
	must(t, s.Prune(time.Now()))
	h, err = s.History("a.on", base, time.Now(), 1)
	must(t, err)
	if c := h.Changes[""]; len(c) != 3 || c[0].At != base.Add(5*time.Minute).UnixMilli() {
		t.Fatalf("kept %v", c)
	}
	// What held at the start of the time asked for is part of the answer.
	h, err = s.History("a.on", base.Add(5*time.Minute+30*time.Second), time.Now(), 1)
	must(t, err)
	if c := h.Changes[""]; len(c) != 3 {
		t.Fatalf("from the middle: %v", c)
	}
	must(t, s.Close())

	// A metric taken out of the code takes its history along; the others keep theirs.
	s = open(t, dir, series1)
	defer s.Close()
	var n int
	must(t, s.db.QueryRow(`select (select count(*) from changes) + (select count(*) from series)`).Scan(&n))
	if n != 0 {
		t.Errorf("%d rows of a removed metric are left", n)
	}
	if _, err := s.History("a.on", base, time.Now(), 1); err == nil {
		t.Error("a removed metric still has a history")
	}
}

func TestPausingStopsOnlyTheBackground(t *testing.T) {
	var reads atomic.Int64
	m := series1
	m.When = Every(10 * time.Millisecond)
	m.Keep = Record(50*time.Millisecond, time.Hour)
	m.Read = One(func(*Host) (float64, error) { return float64(reads.Add(1)), nil })
	quiet := toggle1
	quiet.Keep = LatestOnly()
	quiet.Read = single(func(*Host) (bool, error) {
		t.Error("read something without a history in the background")
		return true, nil
	})
	control := Toggle{Name: "a.collecting", On: Collecting, Read: (*Host).Collecting, Keep: NoHistory}.metric()
	dir := t.TempDir()
	s := open(t, dir, m, quiet, control)
	e := NewEngine([]Metric{m, quiet, control}, "", s)
	ctx, stop := context.WithCancel(context.Background())
	defer stop()
	go e.Run(ctx)
	during := func(d time.Duration) int64 {
		before := reads.Load()
		time.Sleep(d)
		return reads.Load() - before
	}
	// Nobody watches: once per step of the history, not once per beat.
	if n := during(500 * time.Millisecond); n < 5 || n > 14 {
		t.Errorf("read %d times in ten steps", n)
	}
	switched := make(chan Reading, 100)
	_, err := e.Watch([]string{"a.collecting"}, func(r Reading) { switched <- r })
	must(t, err)
	if r := until(t, switched, OK); r.Values[""] != true {
		t.Fatalf("collecting began as %v", r)
	}
	must(t, e.Collect(false))
	if r := until(t, switched, OK); r.Values[""] != false {
		t.Fatalf("after pausing: %v", r)
	}
	time.Sleep(60 * time.Millisecond)
	if n := during(200 * time.Millisecond); n != 0 {
		t.Errorf("read %d times while paused", n)
	}
	// A window still gets live readings, and they stay out of the history.
	must(t, s.Flush())
	rows := func() (n int) { must(t, s.db.QueryRow(`select count(*) from raw`).Scan(&n)); return n }
	kept := rows()
	live := make(chan Reading, 1000)
	cancel, err := e.Watch([]string{"a.load"}, func(r Reading) { live <- r })
	must(t, err)
	until(t, live, OK)
	if n := during(200 * time.Millisecond); n < 10 {
		t.Errorf("a window got only %d readings", n)
	}
	cancel()
	must(t, s.Flush())
	if n := rows(); n != kept {
		t.Errorf("paused, but %d rows were added", n-kept)
	}
	stop()
	must(t, s.Close())
	// It stays paused after a restart.
	s = open(t, dir, m, quiet, control)
	defer s.Close()
	if on, err := s.Collecting(); on || err != nil {
		t.Errorf("after a restart: %v, %v", on, err)
	}
}

func TestAHistoryThatCanNotBeWrittenIsReported(t *testing.T) {
	if _, err := OpenStore(filepath.Join("/proc", "nope"), nil); err == nil {
		t.Error("opened a history in /proc")
	}
	dir := t.TempDir()
	must(t, os.WriteFile(dir+"/history.db", []byte("this is not a database, however long it goes on"), 0o600))
	if _, err := OpenStore(dir, nil); err == nil {
		t.Error("opened something that isn't a database")
	}
	s := open(t, t.TempDir(), series1)
	s.db.Close()
	s.add(series1, reading(series1, time.Now(), 1.0))
	s.add(series1, reading(series1, time.Now().Add(time.Minute), 1.0))
	if s.Flush() == nil {
		t.Error("wrote to a closed database")
	}
	if _, err := s.Collecting(); err == nil || len(s.queue) != 1 {
		t.Errorf("after a failure: %v, %d waiting", err, len(s.queue))
	}
	var none *Store
	if _, err := none.History("a.load", time.Now().Add(-time.Hour), time.Now(), 1); err == nil {
		t.Error("no store has a history")
	}
}
