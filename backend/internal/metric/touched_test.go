package metric

import (
	"context"
	"os"
	"path/filepath"
	"sync/atomic"
	"testing"
	"time"
)

// What files tell of in part goes on being read on its beat, and is read at once when they change.
func TestABeatGoesOnBesideFiles(t *testing.T) {
	home := t.TempDir()
	t.Setenv("HOME", home)
	for _, c := range []struct {
		every       time.Duration
		untouched   int64
		clock       time.Duration
		description string
	}{
		{100 * time.Millisecond, 3, 100 * time.Millisecond, "a short beat"},
		{time.Hour, 0, time.Hour, "a long one"},
	} {
		var reads atomic.Int64
		m := Metric{
			Name: "a.b", Unit: Count, When: EveryAnd(c.every, "drawn"),
			Read: One(func(*Host) (float64, error) { return float64(reads.Add(1)), nil }),
		}
		if m.Clock() != c.clock {
			t.Errorf("%s: is read every %s", c.description, m.Clock())
		}
		e := NewEngine([]Metric{m}, "", nil)
		e.trust = 100 * time.Millisecond
		ctx, stop := context.WithCancel(context.Background())
		go e.Run(ctx)
		cancel, err := e.Watch([]string{"a.b"}, func(Reading) {})
		if err != nil {
			t.Fatal(err)
		}
		time.Sleep(600 * time.Millisecond)
		before := reads.Load()
		time.Sleep(600 * time.Millisecond)
		if n := reads.Load() - before; n < c.untouched || c.untouched == 0 && n > 0 {
			t.Errorf("%s: read %d times while nothing changed", c.description, n)
		}
		before = reads.Load()
		if err := os.WriteFile(filepath.Join(home, "drawn"), []byte(c.description), 0o644); err != nil {
			t.Fatal(err)
		}
		time.Sleep(400 * time.Millisecond)
		if reads.Load() == before {
			t.Errorf("%s: not read when the file changed", c.description)
		}
		cancel()
		stop()
	}
}

func TestFilesAreReadAsTheyChange(t *testing.T) {
	home := t.TempDir()
	t.Setenv("HOME", home)
	at := func(name string) string { return filepath.Join(home, name) }
	do := func(err error) {
		t.Helper()
		if err != nil {
			t.Fatal(err)
		}
	}
	write := func(name, words string) {
		t.Helper()
		do(os.MkdirAll(filepath.Dir(at(name)), 0o755))
		do(os.WriteFile(at(name), []byte(words), 0o644))
	}
	write("theme/colors", "one")
	write("dotfiles/config", "one")
	do(os.Symlink(at("dotfiles/config"), at("config")))
	do(os.Mkdir(at("themes"), 0o755))

	var reads atomic.Int64
	e := NewEngine([]Metric{{
		Name: "a.b", Unit: Count, When: Files(50*time.Millisecond, "theme/colors", "config", "themes/", "later/on/name"),
		Read: One(func(*Host) (float64, error) { return float64(reads.Add(1)), nil }),
	}}, "", nil)
	e.trust = 100 * time.Millisecond
	ctx, stop := context.WithCancel(context.Background())
	defer stop()
	go e.Run(ctx)
	cancel, err := e.Watch([]string{"a.b"}, func(Reading) {})
	do(err)
	defer cancel()
	time.Sleep(600 * time.Millisecond)

	for _, change := range []struct {
		how  string
		make func()
		read bool
	}{
		{"nothing", func() {}, false},
		{"another file beside it", func() { write("theme/other", "x") }, false},
		{"written in place", func() { write("theme/colors", "two") }, true},
		{"replaced", func() { write("theme/new", "three"); do(os.Rename(at("theme/new"), at("theme/colors"))) }, true},
		{"its folder replaced", func() {
			write("next/colors", "four")
			do(os.RemoveAll(at("theme")))
			do(os.Rename(at("next"), at("theme")))
		}, true},
		{"written in the new folder", func() { write("theme/colors", "five") }, true},
		{"written where it is linked to", func() { write("dotfiles/config", "two") }, true},
		{"a folder added", func() { do(os.Mkdir(at("themes/mine"), 0o755)) }, true},
		{"there for the first time", func() { write("later/on/name", "one") }, true},
		{"written after that", func() { write("later/on/name", "two") }, true},
		{"removed", func() { do(os.Remove(at("later/on/name"))) }, true},
	} {
		before := reads.Load()
		change.make()
		time.Sleep(400 * time.Millisecond)
		if n := reads.Load() - before; (n > 0) != change.read || n > 3 {
			t.Errorf("%s: read %d times", change.how, n)
		}
	}
}
