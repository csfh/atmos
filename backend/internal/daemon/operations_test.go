package daemon

import "testing"

func TestRequests(t *testing.T) {
	socket, _, _ := start(t, &Daemon{}, 0)
	c := dial(t, socket)
	got := c.reply(t, `{"id":7,"op":"metrics.get","names":["a.b"]}`)
	reading := got["result"].(map[string]any)["readings"].([]any)[0].(map[string]any)
	if got["id"] != 7.0 || reading["state"] != "ok" {
		t.Fatalf("get gave %v", got)
	}
	list := c.reply(t, `{"op":"metrics.list"}`)["result"].(map[string]any)["metrics"].([]any)
	if one := list[0].(map[string]any); one["name"] != "a.b" || one["kind"] != "timeseries" || one["unit"] != "count" || one["writable"] != false {
		t.Errorf("the list has %v", list)
	}
	if got := c.reply(t, `{"op":"metrics.refresh"}`); got["ok"] != true {
		t.Fatalf("refresh gave %v", got)
	}
	for body, code := range map[string]string{
		`{"op":"metrics.get","names":["x.y"]}`:           "bad_request",
		`{"op":"metrics.watch","names":["a.b","x.y"]}`:   "bad_request",
		`{"op":"metrics.history","names":["a.b"]}`:       "unavailable",
		`{"op":"settings.set","key":"gapsIn","value":1}`: "bad_request",
		`{"op":"actions.run","key":"x.y","value":[1]}`:   "bad_request",
		`"nonsense"`: "bad_request",
	} {
		if got := c.reply(t, body); got["ok"] != false || got["error"].(map[string]any)["code"] != code {
			t.Errorf("%s gave %v", body, got)
		}
	}
}
