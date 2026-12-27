package metric

import (
	"os"
	"testing"
	"time"
)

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
