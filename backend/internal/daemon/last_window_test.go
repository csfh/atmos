package daemon

import (
	"strings"
	"testing"
)

func TestTheNextWindowOpensLikeTheLast(t *testing.T) {
	d := &Daemon{State: t.TempDir()}
	socket, _, _ := start(t, d, 0)
	c := dial(t, socket)
	c.next(t) // hello
	last := func() any { return c.reply(t, `{"id": 1, "op": "window.last"}`)["result"].(map[string]any)["window"] }
	if got := last(); got != "" {
		t.Errorf("before the first one: %v", got)
	}
	for _, text := range []string{`{"text_size": 12}`, `{"text_size": 14}`} {
		if m := c.reply(t, `{"id": 2, "op": "window.keep", "value": `+quoted(text)+`}`); m["ok"] != true {
			t.Fatalf("%v", m)
		}
		if got := last(); got != text {
			t.Errorf("%v", got)
		}
	}
	for _, bad := range []string{`{"a": 1}`, quoted(strings.Repeat("a", windowLimit+1))} {
		if m := c.reply(t, `{"id": 3, "op": "window.keep", "value": `+bad+`}`); m["ok"] == true {
			t.Errorf("kept %.20s", bad)
		}
	}
	if got := last(); got != `{"text_size": 14}` {
		t.Errorf("%v", got)
	}
}

func quoted(text string) string { return `"` + strings.ReplaceAll(text, `"`, `\"`) + `"` }
