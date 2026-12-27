package metric

import (
	"context"
	"errors"
	"fmt"
	"strings"
	"sync"
	"testing"
	"time"
)

// box is a machine with one setting. stuck ignores changes; late takes them after a while.
type box struct {
	mu    sync.Mutex
	value any
	stuck bool
	late  time.Duration
	wrote int
}

func (b *box) get() any { b.mu.Lock(); defer b.mu.Unlock(); return b.value }

func (b *box) set(v any) error {
	b.mu.Lock()
	defer b.mu.Unlock()
	b.wrote++
	if b.stuck {
		return nil
	}
	if b.late > 0 {
		time.AfterFunc(b.late, func() { b.mu.Lock(); b.value = v; b.mu.Unlock() })
		return nil
	}
	b.value = v
	return nil
}

func (b *box) level(try Trial) Definition {
	return Level{
		Name: "a.level", Unit: Percent, Max: 100, Step: 5, On: Every(time.Hour), Trial: try, Keep: NoHistory,
		Read:  func(*Host) (float64, error) { return b.get().(float64), nil },
		Write: func(_ *Host, v float64) error { return b.set(v) },
	}
}

func running(t *testing.T, store *Store, all ...Definition) *Engine {
	t.Helper()
	var metrics []Metric
	for _, d := range all {
		if err := validate(d.metric()); err != nil {
			t.Fatal(err)
		}
		metrics = append(metrics, d.metric())
	}
	e := NewEngine(metrics, t.TempDir(), store)
	e.settleFor, e.trialFor = 300*time.Millisecond, 150*time.Millisecond
	ctx, stop := context.WithCancel(context.Background())
	done := make(chan struct{})
	go func() { defer close(done); e.Run(ctx) }()
	t.Cleanup(func() { stop(); <-done; e.EndTrials() })
	return e
}

// put is Set for who only wants to know whether it worked.
func put(e *Engine, name string, value any) error {
	_, err := e.Set(name, value)
	return err
}

// told lists what was changed, latest first, each as in "a.level: 5 → 10".
func told(t *testing.T, e *Engine) []string {
	t.Helper()
	rows, err := e.host(time.Now()).Journal()
	if err != nil {
		t.Fatal(err)
	}
	out := []string{}
	for _, row := range rows {
		out = append(out, toldOf(row))
	}
	return out
}

func toldOf(row Row) string {
	said := row["name"].(string)
	if row["of"] != nil {
		said += " " + row["of"].(string)
	}
	if row["was"] != nil && row["now"] != nil {
		said += fmt.Sprint(": ", row["was"], " → ", row["now"])
	}
	if row["undone"] == true {
		said += " (undone)"
	}
	return said
}

func eventually(t *testing.T, what string, ok func() bool) {
	t.Helper()
	for deadline := time.Now().Add(5 * time.Second); !ok(); time.Sleep(time.Millisecond) {
		if time.Now().After(deadline) {
			t.Fatalf("never: %s", what)
		}
	}
}

func wants(t *testing.T, err error, part string) {
	t.Helper()
	if err == nil || !strings.Contains(err.Error(), part) {
		t.Errorf("want an error with %q, got %v", part, err)
	}
}

func one(v float64) Reader { return One(func(*Host) (float64, error) { return v, nil }) }

func engine(t *testing.T, timeout time.Duration, all ...Metric) *Engine {
	e := NewEngine(all, "", nil)
	e.timeout = timeout
	ctx, stop := context.WithCancel(context.Background())
	t.Cleanup(stop)
	go e.Run(ctx)
	return e
}

// until waits for a reading in the wanted state.
func until(t *testing.T, readings chan Reading, want State) Reading {
	t.Helper()
	deadline := time.After(5 * time.Second)
	for {
		select {
		case r := <-readings:
			if r.State == want {
				return r
			}
		case <-deadline:
			t.Fatalf("no %s reading", want)
		}
	}
}

// lamps are several of the same, which an action changes one of.
type lamps struct {
	mu sync.Mutex
	is map[string]string
}

func (l *lamps) get(name string) string { l.mu.Lock(); defer l.mu.Unlock(); return l.is[name] }

// offer adds b.set for them, until the test ends.
func (l *lamps) offer(t *testing.T, try bool) {
	t.Helper()
	Offer(Action{
		Name: "b.set", Takes: []Column{TextColumn("lamp"), TextColumn("to")},
		Run: func(_ *Host, a Args) (string, error) {
			if a.Text("to") == "ultraviolet" {
				return "", errors.New("no such color")
			}
			l.mu.Lock()
			defer l.mu.Unlock()
			l.is[a.Text("lamp")] = a.Text("to")
			return "", nil
		},
		Changes: func(_ *Host, a Args) (Effect, error) {
			was := l.get(a.Text("lamp"))
			return Effect{Of: a.Text("lamp"), Was: was, Now: a.Text("to"), Undo: Back("b.set", a.With("to", was)), Trial: try}, nil
		},
	})
	t.Cleanup(func() { delete(actions, "b.set") })
}

func history(t *testing.T, dir string) *Store {
	t.Helper()
	s, err := OpenStore(dir, nil)
	if err != nil {
		t.Fatal(err)
	}
	return s
}

// apart has what was changed so far be long ago, so that the next change is one of its own.
func apart(e *Engine) {
	e.journal.mu.Lock()
	defer e.journal.mu.Unlock()
	for _, c := range e.journal.all {
		c.At -= time.Minute.Milliseconds()
	}
}

func change(t *testing.T, e *Engine, name string, values ...any) {
	t.Helper()
	for _, v := range values {
		apart(e)
		if err := put(e, name, v); err != nil {
			t.Fatal(err)
		}
	}
}

func light(t *testing.T, e *Engine, lamp string, colors ...string) {
	t.Helper()
	for _, to := range colors {
		apart(e)
		if _, err := e.Do("b.set", map[string]any{"lamp": lamp, "to": to}); err != nil {
			t.Fatal(err)
		}
	}
}

// marked are the ids of the rows with something in a column.
func marked(t *testing.T, e *Engine, column string, is any) []string {
	t.Helper()
	rows, err := e.host(time.Now()).Journal()
	if err != nil {
		t.Fatal(err)
	}
	ids := []string{}
	for _, row := range rows {
		if row[column] == is {
			ids = append(ids, row["id"].(string))
		}
	}
	return ids
}

func keep(e *Engine, id string) error {
	_, err := e.Keep(id)
	return err
}
