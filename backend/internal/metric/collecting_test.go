package metric

import (
	"context"
	"os"
	"path/filepath"
	"sync/atomic"
	"testing"
	"time"
)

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
