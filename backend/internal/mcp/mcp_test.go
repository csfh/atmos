package mcp

import (
	"bytes"
	"encoding/json"
	"errors"
	"strings"
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
	_ "github.com/csfh/atmos/backend/internal/metrics"
	"github.com/csfh/atmos/backend/internal/wire"
)

// Every tool is a request to atmosd, for any setting and any action.
func TestToolsAskAtmosd(t *testing.T) {
	var asked string
	ask := func(op string, fields map[string]any) (any, error) {
		body, _ := json.Marshal(fields)
		asked = op + " " + string(body)
		if fields["key"] == "no.such" {
			return nil, errors.New("unknown metric: no.such")
		}
		return map[string]any{"said": "fine"}, nil
	}
	for _, c := range []struct{ tool, args, asks, says string }{
		{"read", `{"names":["cpu.usage","environment.variables"]}`, `metrics.get {"names":["cpu.usage","environment.variables"]}`, "fine"},
		{"set", `{"name":"windows.border","value":3}`, `metrics.set {"key":"windows.border","value":3}`, "fine"},
		{"set", `{"name":"security.firewall","value":false}`, `metrics.set {"key":"security.firewall","value":false}`, "fine"},
		{"set", `{"name":"no.such","value":3}`, `metrics.set {"key":"no.such","value":3}`, "unknown metric"},
		{"run", `{"action":"hooks.set","with":{"path":"x","on":true}}`, `actions.run {"key":"hooks.set","value":{"on":true,"path":"x"}}`, "fine"},
		{"run", `{"action":"audio.test"}`, `actions.run {"key":"audio.test"}`, "fine"},
		{"undo", `{}`, `changes.undo {}`, "fine"},
		{"undo", `{"id":"4"}`, `changes.undo {"key":"4"}`, "fine"},
		{"redo", `{"id":"4"}`, `changes.redo {"key":"4"}`, "fine"},
		{"keep", `{}`, `changes.keep {}`, "fine"},
		{"pages", `{}`, `pages.list {}`, "fine"},
		{"page", `{"page":"sound"}`, `pages.get {"key":"sound"}`, "fine"},
		{"search", `{"words":"night light"}`, `search {"key":"night light"}`, "fine"},
		{"read", `{}`, "", "read needs names"},
		{"set", `{"name":"windows.border"}`, "", "set needs value"},
		{"run", `{}`, "", "run needs action"},
		{"no_such", `{}`, "", "no tool"},
	} {
		asked = ""
		in := strings.NewReader(`{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"` + c.tool + `","arguments":` + c.args + "}}\n")
		var out bytes.Buffer
		if err := Serve(in, &out, "1", ask); err != nil {
			t.Fatal(err)
		}
		if got := out.String(); asked != c.asks || !strings.Contains(got, c.says) || strings.Contains(got, "isError") == (c.says == "fine") {
			t.Errorf("%s %s asked %q and answered %s", c.tool, c.args, asked, got)
		}
	}
}

// overTheSocket is a value as it comes out of the socket.
func overTheSocket(t *testing.T, v any) any {
	t.Helper()
	message, err := wire.Encode(v)
	if err != nil {
		t.Fatal(err)
	}
	var out any
	if err := wire.Decode(message[4:], &out); err != nil {
		t.Fatal(err)
	}
	return wire.Plain(out)
}

// The columns of a table are left out, and all else stays.
func TestTheListIsShort(t *testing.T) {
	var asked any
	ask := func(_ string, with map[string]any) (any, error) {
		asked = with["key"]
		return overTheSocket(t, metric.Catalogue(metric.All(), metric.Actions())), nil
	}
	out, err := call("list", given{"about": "dock"}, ask)
	if err != nil || asked != "dock" {
		t.Fatal(asked, err)
	}
	all := out.(map[string]any)
	if len(all["metrics"].([]any)) != len(metric.All()) || len(all["actions"].([]any)) != len(metric.Actions()) {
		t.Error("something is missing")
	}
	for _, row := range all["metrics"].([]any) {
		if row.(map[string]any)["columns"] != nil {
			t.Errorf("%v has its columns", row)
		}
	}
}

func TestActionsAreForTablesThatThereAre(t *testing.T) {
	for _, a := range metric.Actions() {
		if _, ok := metric.Named(a.Table); a.Table != "" && !ok {
			t.Errorf("%s is for the rows of %s, which there is not", a.Name, a.Table)
		}
	}
}

func TestChangesAreTheLatest(t *testing.T) {
	reading := map[string]any{"rows": []any{map[string]any{"id": "2"}, map[string]any{"id": "1"}}}
	ask := func(string, map[string]any) (any, error) { return map[string]any{"readings": []any{reading}}, nil }
	for most, want := range map[any]int{nil: 2, 1.0: 1, 9.0: 2} {
		got, err := call("changes", given{"most": most}, ask)
		if err != nil || len(got.(map[string]any)["changes"].([]any)) != want {
			t.Errorf("%v: %v, %v", most, got, err)
		}
	}
	reading["reason"] = "history isn't available"
	if _, err := call("changes", nil, ask); err == nil {
		t.Error("it didn't say why there are none")
	}
}

func TestTheProtocol(t *testing.T) {
	in := `{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05"}}
{"jsonrpc":"2.0","method":"notifications/initialized"}
nonsense
{"jsonrpc":"2.0","id":2,"method":"tools/list"}
{"jsonrpc":"2.0","id":3,"method":"resources/list"}
`
	var out bytes.Buffer
	if err := Serve(strings.NewReader(in), &out, "1", nil); err != nil {
		t.Fatal(err)
	}
	lines := strings.Split(strings.TrimSpace(out.String()), "\n")
	for i, want := range []string{`"protocolVersion":"2024-11-05"`, "-32700", `"inputSchema"`, "-32601"} {
		if len(lines) != 4 || !strings.Contains(lines[i], want) {
			t.Fatalf("answer %d has no %s: %q", i, want, lines)
		}
	}
}

// A history ends now, and is a day long in 24 steps unless somebody asks for another.
func TestHistoryIsOfTheLastHours(t *testing.T) {
	for _, c := range []struct {
		args  given
		hours int64
		steps int
	}{
		{given{"name": "cpu.usage"}, 24, 24},
		{given{"name": "cpu.usage", "hours": 1.0, "points": 12.0}, 1, 12},
		{given{"name": "cpu.usage", "hours": -1.0, "points": 0.0}, 24, 24},
	} {
		var op string
		var fields map[string]any
		_, err := history(c.args, func(asked string, with map[string]any) (any, error) {
			op, fields = asked, with
			return nil, nil
		})
		span := fields["until"].(int64) - fields["since"].(int64)
		if err != nil || op != "metrics.history" || span != c.hours*3_600_000 || fields["points"] != c.steps {
			t.Errorf("%v asks %s %v, %v", c.args, op, fields, err)
		}
	}
}
