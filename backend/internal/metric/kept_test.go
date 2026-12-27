package metric

import (
	"os"
	"path/filepath"
	"testing"
	"time"
)

func TestAProgramThatReadsAFileIsAskedOnceForEachOfItsContents(t *testing.T) {
	dir := t.TempDir()
	file, runs := filepath.Join(dir, "settings"), filepath.Join(dir, "runs")
	write := func(words string) {
		// As dconf does it, in place of the last one.
		if err := os.WriteFile(file+".new", []byte(words), 0o600); err != nil {
			t.Fatal(err)
		}
		if err := os.Rename(file+".new", file); err != nil {
			t.Fatal(err)
		}
	}
	e, now := NewEngine(nil, "", nil), time.Now()
	asked := func(after time.Duration, want string, times int) {
		t.Helper()
		got, err := e.host(now.Add(after)).CommandOf(file, "sh", "-c", `echo >> "$1"; cat "$0"`, file, runs)
		if err != nil || got != want {
			t.Fatalf("got %q, %v, not %q", got, err, want)
		}
		if n, _ := os.ReadFile(runs); len(n) != times {
			t.Fatalf("it ran %d times, not %d", len(n), times)
		}
	}
	write("one")
	asked(0, "one", 1)
	asked(2*time.Second, "one", 1)
	write("two") // as long as the last
	asked(4*time.Second, "two", 2)
	asked(6*time.Second, "two", 2)
	asked(2*time.Minute, "two", 3)
	// Whoever changes something, or looks again, is told what is so.
	if err := e.host(now).Run("true"); err != nil {
		t.Fatal(err)
	}
	asked(2*time.Minute, "two", 4)
	e.Refresh()
	asked(2*time.Minute, "two", 5)
	// With no file to go by, it is asked every time.
	for want := range 2 {
		if _, err := e.host(now).CommandOf(file+" of nobody", "sh", "-c", `echo >> "$0"`, runs); err != nil {
			t.Fatal(err)
		}
		if n, _ := os.ReadFile(runs); len(n) != 6+want {
			t.Fatalf("it ran %d times, not %d", len(n), 6+want)
		}
	}
}

func TestANoIsKeptAsLongAsAYes(t *testing.T) {
	dir := t.TempDir()
	rules, runs := filepath.Join(dir, "rules"), filepath.Join(dir, "runs")
	if err := os.Mkdir(rules, 0o700); err != nil {
		t.Fatal(err)
	}
	e, now := NewEngine(nil, "", nil), time.Now()
	asked := func(after time.Duration, script string, want bool, times int) {
		t.Helper()
		h := e.host(now.Add(after))
		if got := h.AgreesWhile(h.SignOf(filepath.Join(dir, "nothing"), rules), "sh", "-c", `echo >> "$1"; `+script, rules, runs); got != want {
			t.Fatalf("got %v, not %v", got, want)
		}
		if n, _ := os.ReadFile(runs); len(n) != times {
			t.Fatalf("it ran %d times, not %d", len(n), times)
		}
	}
	const rule = `[ -e "$0/rule" ]`
	asked(0, rule, false, 1)
	asked(2*time.Second, rule, false, 1)
	if err := os.WriteFile(filepath.Join(rules, "rule"), nil, 0o600); err != nil {
		t.Fatal(err)
	}
	asked(4*time.Second, rule, true, 2)
	asked(6*time.Second, rule, true, 2)
	if err := os.Remove(filepath.Join(rules, "rule")); err != nil {
		t.Fatal(err)
	}
	asked(8*time.Second, rule, false, 3)
	asked(2*time.Minute, rule, false, 4)
	// One that didn't get to answer is asked again.
	asked(0, "kill -9 $$", false, 5)
	asked(2*time.Second, "kill -9 $$", false, 6)
}
