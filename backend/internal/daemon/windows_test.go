package daemon

import (
	"errors"
	"testing"
	"time"
)

// event reads on until there is one of this name.
func (c *client) event(t *testing.T, name string) map[string]any {
	t.Helper()
	for {
		if m := c.next(t); m["event"] == name {
			result, _ := m["result"].(map[string]any)
			return result
		}
	}
}

func TestOneWindowIsEnough(t *testing.T) {
	socket, _, _ := start(t, &Daemon{}, 0)
	open := func(c *client, body string) bool {
		t.Helper()
		answer := c.reply(t, `{"id":1,"op":"window.open",`+body+`}`)
		result, _ := answer["result"].(map[string]any)
		shown, ok := result["shown"].(bool)
		if !ok {
			t.Fatalf("%v", answer)
		}
		return shown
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

	// One that is gone isn't asked, and asking for nothing only takes the place.
	second.Close()
	fourth := dial(t, socket)
	time.Sleep(patience + 100*time.Millisecond) // for the third, which nobody came for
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

func TestAClientCanHaveItRestart(t *testing.T) {
	socket, _, ended := start(t, &Daemon{}, 0)
	c := dial(t, socket)
	c.ask(t, `{"id":1,"op":"daemon.restart"}`)
	c.event(t, "restarting")
	if err := ends(t, ended); !errors.Is(err, ErrRestart) {
		t.Errorf("it ended with %v", err)
	}
}
