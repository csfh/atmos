package metric

import (
	"errors"
	"slices"
	"sync"
	"testing"
	"time"
)

func TestActions(t *testing.T) {
	defer func() { actions = map[string]Action{} }()
	actions = map[string]Action{}
	var got Args
	Offer(Action{
		Name: "a.greet", Takes: []Column{TextColumn("who"), NumberColumn("times", Count).Optional()},
		Run: func(_ *Host, a Args) (string, error) { got = a; return "hello " + a.Text("who"), nil },
	})
	Offer(Action{
		Name:    "a.pair",
		Changes: func(*Host, Args) (Effect, error) { return Effect{Of: "Mouse"}, nil },
		Run:     func(*Host, Args) (string, error) { return "", nil },
	})
	Offer(Action{
		Name:    "a.fail",
		Changes: func(*Host, Args) (Effect, error) { return Effect{Of: "nothing"}, nil },
		Run:     func(*Host, Args) (string, error) { return "", errors.New("no") },
	})
	Offer(Action{
		Name:    "a.refuse",
		Changes: func(*Host, Args) (Effect, error) { return Effect{}, errors.New("it is gone") },
		Run:     func(*Host, Args) (string, error) { panic("must not run") },
	})
	e := running(t, nil)
	done, err := e.Do("a.greet", map[string]any{"who": "Ada"})
	if err != nil || done.Said != "hello Ada" || done.Change != nil || got.Number("times") != 0 {
		t.Errorf("%v %v %v", done, err, got)
	}
	for given, want := range map[string]map[string]any{
		"needs who": {}, "not text": {"who": 1.0}, "takes no x": {"who": "a", "x": true},
	} {
		_, err := e.Do("a.greet", want)
		wants(t, err, given)
		if Code(err) != "bad_request" {
			t.Errorf("%v is %s", err, Code(err))
		}
	}
	for name, why := range map[string]string{"a.fail": "no", "a.refuse": "it is gone", "a.none": "unknown action"} {
		_, err := e.Do(name, nil)
		wants(t, err, why)
	}
	// What was done, but not what failed or changes nothing.
	if done, err := e.Do("a.pair", nil); err != nil || toldOf(done.Change) != "a.pair Mouse" || done.Change["undo"] != nil {
		t.Errorf("%v %v", done, err)
	}
	if got := told(t, e); !slices.Equal(got, []string{"a.pair Mouse"}) {
		t.Errorf("%q", got)
	}
	_, err = e.Undo("")
	wants(t, err, "nothing to undo")
	_, err = e.Undo("1")
	wants(t, err, "can't be undone")
}

// What turns something on and what turns it off wait for each other, and nothing else waits for them.
func TestActionsOfOneQueueWait(t *testing.T) {
	defer func() { actions = map[string]Action{} }()
	actions = map[string]Action{}
	began, end := make(chan string, 3), make(chan struct{})
	for name, queue := range map[string]string{"a.on": "a", "a.off": "a", "a.other": ""} {
		Offer(Action{Name: name, Queue: queue, Run: func(*Host, Args) (string, error) {
			began <- name
			<-end
			return "", nil
		}})
	}
	e := running(t, nil)
	var all sync.WaitGroup
	do := func(name string) { all.Go(func() { _, _ = e.Do(name, nil) }) }
	do("a.on")
	if got := <-began; got != "a.on" {
		t.Fatal(got)
	}
	do("a.off")
	do("a.other")
	if got := <-began; got != "a.other" {
		t.Errorf("%s began first", got)
	}
	select {
	case got := <-began:
		t.Errorf("%s didn't wait", got)
	case <-time.After(50 * time.Millisecond):
	}
	close(end)
	all.Wait()
	if got := <-began; got != "a.off" {
		t.Error(got)
	}
}
