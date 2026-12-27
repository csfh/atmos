package daemon

import (
	"fmt"
	"os"
	"sync"
	"sync/atomic"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// setting is a switch that is on trial when it changes.
func setting(on *atomic.Bool, fail error) metric.Metric {
	return metric.New(metric.Toggle{
		Name: "a.switch", On: metric.Every(time.Hour), Keep: metric.NoHistory, Trial: true,
		Read: func(*metric.Host) (bool, error) { return on.Load(), nil },
		Write: func(_ *metric.Host, v bool) error {
			if fail == nil {
				on.Store(v)
			}
			return fail
		},
	})
}

// change is the change that an answer tells of.
func change(answer map[string]any) map[string]any {
	result, _ := answer["result"].(map[string]any)
	made, _ := result["change"].(map[string]any)
	return made
}

func TestAChangeIsAnsweredAndTakenBackWhenItStops(t *testing.T) {
	var on atomic.Bool
	socket, _, ended := start(t, &Daemon{Metrics: []metric.Metric{setting(&on, nil)}}, 0)
	c := dial(t, socket)
	if got := c.reply(t, `{"id":4,"op":"metrics.set","key":"a.switch","value":"yes"}`); got["ok"] != false {
		t.Errorf("text for a switch gave %v", got)
	}
	got := c.reply(t, `{"id":5,"op":"metrics.set","key":"a.switch","value":true}`)
	if made := change(got); got["ok"] != true || got["id"] != 5.0 || made["was"] != "false" || made["now"] != "true" || made["until"] == nil || !on.Load() {
		t.Errorf("setting gave %v", got)
	}
	if got := change(c.reply(t, `{"op":"changes.keep","key":"1"}`)); got["id"] != "1" || got["until"] != nil {
		t.Errorf("keeping gave %v", got)
	}
	if got := c.reply(t, `{"op":"changes.keep"}`); got["ok"] != false {
		t.Errorf("keeping it again gave %v", got)
	}
	if got := change(c.reply(t, `{"op":"changes.undo"}`)); got["undone"] != true || got["next"] != "redo" || on.Load() {
		t.Errorf("undoing gave %v", got)
	}
	if got := change(c.reply(t, `{"op":"changes.redo","key":"1"}`)); got["undone"] != nil || got["until"] == nil || !on.Load() {
		t.Errorf("redoing gave %v", got)
	}
	c.reply(t, `{"op":"changes.keep"}`)
	c.reply(t, `{"op":"metrics.set","key":"a.switch","value":false}`)
	c.reply(t, `{"op":"daemon.stop"}`)
	if err := ends(t, ended); err != nil {
		t.Error(err)
	}
	if !on.Load() {
		t.Error("a change nobody kept outlived atmosd")
	}
}

// Undone at once, it is the change that was asked for just before, and not the one before that. What is set after that
// is set once it is undone, and stays.
func TestUndoingWaitsForTheChangeBefore(t *testing.T) {
	level := 1.0
	var mu sync.Mutex
	slow := metric.New(metric.Level{
		Name: "a.level", Unit: metric.Percent, Max: 100, Step: 1, On: metric.Every(time.Hour), Keep: metric.NoHistory,
		Read: func(*metric.Host) (float64, error) { mu.Lock(); defer mu.Unlock(); return level, nil },
		Write: func(_ *metric.Host, v float64) error {
			time.Sleep(50 * time.Millisecond)
			mu.Lock()
			defer mu.Unlock()
			level = v
			return nil
		},
	})
	socket, _, _ := start(t, &Daemon{Metrics: []metric.Metric{slow}}, 0)
	c := dial(t, socket)
	c.next(t) // the greeting
	c.ask(t, `{"id":1,"op":"metrics.set","key":"a.level","value":7}`)
	c.ask(t, `{"id":2,"op":"changes.undo"}`)
	c.ask(t, `{"id":3,"op":"changes.redo"}`)
	for id := 1.0; id <= 3; id++ {
		got := c.next(t)
		made := change(got)
		if got["id"] != id || made["was"] != "1" || made["now"] != "7" || (made["undone"] == true) != (id == 2) {
			t.Errorf("answer %v is %v", id, got)
		}
	}
	c.ask(t, `{"id":4,"op":"changes.undo"}`)
	c.ask(t, `{"id":5,"op":"metrics.set","key":"a.level","value":9}`)
	for id := 4.0; id <= 5; id++ {
		if got := c.next(t); got["id"] != id || id == 5 && change(got)["was"] != "1" {
			t.Errorf("answer %v is %v", id, got)
		}
	}
	if mu.Lock(); level != 9 {
		t.Errorf("it is %v", level)
	}
	mu.Unlock()
}

func TestARefusedChangeSaysWhy(t *testing.T) {
	var on atomic.Bool
	d := &Daemon{Metrics: []metric.Metric{setting(&on, fmt.Errorf("not you: %w", os.ErrPermission))}}
	socket, _, _ := start(t, d, 0)
	got := dial(t, socket).reply(t, `{"op":"metrics.set","key":"a.switch","value":true}`)
	if e, _ := got["error"].(map[string]any); e["code"] != "denied" || e["message"] != "not you: permission denied" || e["about"] != nil {
		t.Errorf("got %v", got)
	}
	// What was given is wrong here, and not the machine.
	got = dial(t, socket).reply(t, `{"op":"metrics.set","key":"a.switch","value":"loud"}`)
	if e, _ := got["error"].(map[string]any); e["about"] != "value" {
		t.Errorf("got %v", got)
	}
}
