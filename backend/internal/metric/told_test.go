package metric

import (
	"context"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"sync/atomic"
	"syscall"
	"testing"
	"time"
)

func TestWhatAProgramTellsOfIsReadWhenItSaysSo(t *testing.T) {
	dir := t.TempDir()
	said, pid := filepath.Join(dir, "said"), filepath.Join(dir, "pid")
	if err := syscall.Mkfifo(said, 0o600); err != nil {
		t.Fatal(err)
	}
	// Held open, or it would end after the first line.
	pipe, err := os.OpenFile(said, os.O_RDWR, 0)
	if err != nil {
		t.Fatal(err)
	}
	defer pipe.Close()
	var reads atomic.Int64
	source := Told(50*time.Millisecond, func(line string) bool { return strings.HasSuffix(line, "sink") },
		"sh", "-c", `echo $$ > "$1"; exec cat "$0"`, said, pid)
	e := NewEngine([]Metric{{
		Name: "a.b", Unit: Count, When: source,
		Read: One(func(*Host) (float64, error) { return float64(reads.Add(1)), nil }),
	}}, "", nil)
	e.trust = 200 * time.Millisecond
	ctx, stop := context.WithCancel(context.Background())
	defer stop()
	go e.Run(ctx)
	cancel, err := e.Watch([]string{"a.b"}, func(Reading) {})
	if err != nil {
		t.Fatal(err)
	}
	more := func(within time.Duration) int64 {
		before := reads.Load()
		time.Sleep(within)
		return reads.Load() - before
	}
	runs := func() int {
		data, _ := os.ReadFile(pid)
		n, _ := strconv.Atoi(strings.TrimSpace(string(data)))
		if n == 0 || syscall.Kill(n, 0) != nil {
			return 0
		}
		return n
	}
	say := func(line string) {
		if _, err := pipe.WriteString(line + "\n"); err != nil {
			t.Fatal(err)
		}
	}

	if n := more(150 * time.Millisecond); n < 2 || runs() != 0 {
		t.Fatalf("read %d times, on the clock, and %d runs at once", n, runs())
	}
	for deadline := time.Now().Add(10 * time.Second); runs() == 0; time.Sleep(10 * time.Millisecond) {
		if time.Now().After(deadline) {
			t.Fatal("it is never started")
		}
	}
	time.Sleep(700 * time.Millisecond)
	if n := more(400 * time.Millisecond); n != 0 {
		t.Fatalf("read %d times with nothing said", n)
	}
	say("a client")
	if n := more(300 * time.Millisecond); n != 0 {
		t.Fatalf("read %d times for something else", n)
	}
	say("a sink")
	if n := more(150 * time.Millisecond); n != 1 {
		t.Fatalf("read %d times as it was told", n)
	}
	time.Sleep(200 * time.Millisecond)
	for range 20 {
		say("a sink")
	}
	if n := more(600 * time.Millisecond); n < 1 || n > 3 {
		t.Fatalf("read %d times for a burst", n)
	}

	// Without it there is the clock.
	if err := syscall.Kill(runs(), syscall.SIGTERM); err != nil {
		t.Fatal(err)
	}
	time.Sleep(100 * time.Millisecond)
	if n := more(500 * time.Millisecond); n < 4 {
		t.Fatalf("read only %d times after it ended", n)
	}
	cancel()
	time.Sleep(100 * time.Millisecond)

	// It ends with the last who watches.
	if cancel, err = e.Watch([]string{"a.b"}, func(Reading) {}); err != nil {
		t.Fatal(err)
	}
	time.Sleep(600 * time.Millisecond)
	if runs() == 0 {
		t.Fatal("it isn't started again for the next who watches")
	}
	last := runs()
	cancel()
	time.Sleep(200 * time.Millisecond)
	if syscall.Kill(last, 0) == nil {
		t.Fatal("it goes on for nobody")
	}
}
