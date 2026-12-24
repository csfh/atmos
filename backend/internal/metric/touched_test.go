package metric

import (
	"context"
	"os"
	"path/filepath"
	"sync/atomic"
	"testing"
	"time"
)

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
