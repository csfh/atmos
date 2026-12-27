package daemon

import (
	"errors"
	"testing"
	"time"
)

// event reads on until there is one of this name.
func (c *client) event(t *testing.T, name string) map[string]any {
	t.Helper()
	// atmosd goes on to say that it is alive, so there is always something to read.
	for begun := time.Now(); time.Since(begun) < 10*time.Second; {
		if m := c.next(t); m["event"] == name {
			result, _ := m["result"].(map[string]any)
			return result
		}
	}
	t.Fatalf("never heard of %q", name)
	return nil
}

// shown reads on until it is said whether the open window came.
func (c *client) shown(t *testing.T) bool {
	t.Helper()
	for {
		if m := c.next(t); m["event"] == nil {
			result, _ := m["result"].(map[string]any)
			shown, ok := result["shown"].(bool)
			if !ok {
				t.Fatalf("%v", m)
			}
			return shown
		}
	}
}

func TestOneWindowIsEnough(t *testing.T) {
	socket, _, _ := start(t, &Daemon{}, 0)
	open := func(c *client, body string) bool {
		t.Helper()
		c.ask(t, `{"id":1,"op":"window.open",`+body+`}`)
		return c.shown(t)
	}
	first, second, third := dial(t, socket), dial(t, socket), dial(t, socket)
	if open(first, `"key":"here","value":"sound"`) {
		t.Fatal("there was none yet")
	}
	if open(second, `"key":"elsewhere","value":"sound"`) {
		t.Fatal("one of another desktop was shown")
	}

	// The first is called, and comes.
	go func() {
		call := first.event(t, "called")
		if call["wanted"] != "power" {
			t.Errorf("called for %v", call["wanted"])
		}
		first.ask(t, `{"id":2,"op":"window.came","key":"`+call["call"].(string)+`"}`)
	}()
	if !open(second, `"key":"here","value":"power"`) {
		t.Fatal("the open window wasn't shown")
	}

	// It hangs, so the one that asks takes its place, and is called from then on.
	if open(second, `"key":"here","value":"power"`) {
		t.Fatal("one that hangs was shown")
	}
	third.ask(t, `{"id":1,"op":"window.open","key":"here","value":"idle"}`)
	if call := second.event(t, "called"); call["wanted"] != "idle" {
		t.Errorf("called for %v", call["wanted"])
	}

	// One that is gone isn't waited for, and asking for nothing only takes the place.
	closed := time.Now()
	second.Close()
	if third.shown(t) || time.Since(closed) > patience/2 {
		t.Errorf("one that is gone was waited for: %v", time.Since(closed))
	}
	fourth := dial(t, socket)
	if open(fourth, `"key":"here"`) {
		t.Error("shown for nothing")
	}
	third.ask(t, `{"id":1,"op":"window.open","key":"here","value":"home"}`)
	fourth.event(t, "called")

	for _, bad := range []string{`{"op":"window.open"}`, `{"op":"window.came","key":"99"}`} {
		if got := dial(t, socket).reply(t, bad); got["ok"] != false {
			t.Errorf("%s gave %v", bad, got)
		}
	}
}

// After a restart of atmosd the open window says that it is there while somebody may wait for another that hangs.
func TestAWindowThatOpensMeanwhileKeepsItsPlace(t *testing.T) {
	socket, _, _ := start(t, &Daemon{}, 0)
	hangs, asks, opens := dial(t, socket), dial(t, socket), dial(t, socket)
	hangs.reply(t, `{"id":1,"op":"window.open","key":"here"}`)
	asks.ask(t, `{"id":1,"op":"window.open","key":"here","value":"sound"}`)
	hangs.event(t, "called")
	opens.reply(t, `{"id":1,"op":"window.open","key":"here"}`)
	call := opens.event(t, "called")
	if call["wanted"] != "sound" {
		t.Errorf("called for %v", call["wanted"])
	}
	opens.ask(t, `{"id":2,"op":"window.came","key":"`+call["call"].(string)+`"}`)
	if !asks.shown(t) {
		t.Error("another window opened next to it")
	}
}

func TestAClientCanHaveItRestart(t *testing.T) {
	socket, _, ended := start(t, &Daemon{}, 0)
	c := dial(t, socket)
	c.ask(t, `{"id":1,"op":"daemon.restart"}`)
	c.event(t, "restarting")
	if err := ends(t, ended); !errors.Is(err, ErrRestart) {
		t.Errorf("it ended with %v", err)
	}
}
