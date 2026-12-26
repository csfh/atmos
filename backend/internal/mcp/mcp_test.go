package mcp

import (
	"bytes"
	"encoding/json"
	"strings"
	"testing"

	"github.com/csfh/atmos/backend/internal/metric"
	_ "github.com/csfh/atmos/backend/internal/metrics"
)

func TestAnAgentReadsAndSetsWhatItMay(t *testing.T) {
	var asked []string
	ask := func(op string, fields map[string]any) (any, error) {
		body, _ := json.Marshal(fields)
		asked = append(asked, op+" "+string(body))
		return "done", nil
	}
	call := func(tool, args string) string {
		in := strings.NewReader(`{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"` + tool + `","arguments":` + args + "}}\n")
		var out bytes.Buffer
		if err := Serve(in, &out, "1", ask); err != nil {
			t.Fatal(err)
		}
		return out.String()
	}
	for _, c := range []struct{ tool, args, want string }{
		{"read", `{"names":["cpu.usage"]}`, "done"},
		{"set", `{"name":"windows.border","value":3}`, "done"},
		{"set", `{"name":"security.firewall","value":false}`, "only be changed by the user"},
		{"set", `{"name":"tweaks.swappiness","value":3}`, "only be changed by the user"},
		{"set", `{"name":"capture.recording_sound","value":"both"}`, "only be changed by the user"},
		{"set", `{"name":"cpu.usage","value":3}`, "only be changed by the user"},
		{"set", `{"name":"no.such","value":3}`, "no setting"},
		{"read", `{"names":["cpu.usage","environment.variables"]}`, "passwords, keys"},
		{"read", `{"names":["notifications.reminders"]}`, "personal notes"},
		{"read", `{}`, "needs names"},
		{"read", `{"names":["atmos.changes"]}`, "the tool changes"},
		{"set", `{"name":"input.layout","value":"dk"}`, "done"},
		{"set", `{"name":"startup.kernel","value":"linux"}`, "done"},
		{"run", `{"action":"camera.set","with":{"id":"A zoom","to":"200"}}`, "done"},
		{"run", `{"action":"camera.set"}`, "needs with"},
		{"run", `{"action":"agents.connect","with":{"id":"claude","on":true}}`, "only be used by the user"},
		{"run", `{"action":"hooks.set","with":{"path":"x","on":true}}`, "only be used by the user"},
		{"run", `{"action":"apps.uninstall","with":{"id":"firefox"}}`, "only be used by the user"},
		{"run", `{"action":"no.such","with":{}}`, "no action"},
		{"no_such", `{}`, "no tool"},
	} {
		if got := call(c.tool, c.args); !strings.Contains(got, c.want) || strings.Contains(got, "isError") == (c.want == "done") {
			t.Errorf("%s %s answered %s", c.tool, c.args, got)
		}
	}
	want := []string{
		`metrics.get {"names":["cpu.usage"]}`,
		`metrics.set {"key":"windows.border","value":3}`,
		`metrics.get {"names":["windows.border"]}`,
		`metrics.set {"key":"input.layout","value":"dk"}`,
		`metrics.get {"names":["input.layout","atmos.trials"]}`,
		`metrics.set {"key":"startup.kernel","value":"linux"}`,
		`metrics.get {"names":["startup.kernel"]}`,
		`actions.run {"key":"camera.set","value":{"id":"A zoom","to":"200"}}`,
		`metrics.get {"names":["atmos.trials","camera.controls"]}`,
	}
	if strings.Join(asked, "\n") != strings.Join(want, "\n") {
		t.Errorf("atmosd was asked %q", asked)
	}
	if list := call("list", `{"starts_with":"environment"}`); strings.Contains(list, "environment.variables") {
		t.Errorf("the list offers variables: %s", list)
	}
}

// An agent sees and undoes only what it could have changed itself.
func TestAnAgentUndoes(t *testing.T) {
	var undone []any
	ask := func(op string, fields map[string]any) (any, error) {
		if op == "actions.run" {
			undone = append(undone, fields["key"], fields["value"].(map[string]any)["id"])
			return nil, nil
		}
		return map[string]any{"readings": []any{map[string]any{"name": "atmos.changes", "rows": []any{
			map[string]any{"id": "5", "name": "camera.set", "now": "Brio, zoom: 100% → 150%", "undo": true},
			map[string]any{"id": "4", "name": "security.firewall", "was": "true", "now": "false", "undo": true},
			map[string]any{"id": "3", "name": "bar.weather_location", "was": "Oslo", "now": "Rome", "undo": true},
			map[string]any{"id": "2", "name": "agents.connect", "now": "Pi: On", "undo": true},
			map[string]any{"id": "1", "name": "windows.border", "was": "2", "now": "3"},
		}}}}, nil
	}
	all, err := call("changes", nil, ask)
	if err != nil {
		t.Fatal(err)
	}
	body, _ := json.Marshal(all)
	want := `[{"id":"5","name":"camera.set","now":"Brio, zoom: 100% → 150%","undo":true},{"id":"1","name":"windows.border","was":"2","now":"3","undo":false}]`
	if string(body) != want {
		t.Errorf("changes are %s", body)
	}
	if some, _ := call("changes", map[string]any{"most": 1.0}, ask); len(some.([]change)) != 1 {
		t.Error("more than asked for")
	}
	for _, id := range []string{"4", "3", "2", "9", ""} {
		if _, err := call("undo", map[string]any{"id": id}, ask); err == nil {
			t.Errorf("an agent undid %q", id)
		}
	}
	if _, err := call("undo", map[string]any{"id": "5"}, ask); err != nil {
		t.Error(err)
	}
	if len(undone) != 2 || undone[0] != "atmos.undo" || undone[1] != "5" {
		t.Errorf("atmosd was asked for %v", undone)
	}
}

// Whatever agents can change of a thing can be undone, and is said where to look for it.
func TestActionsForAgentsHaveTheirTable(t *testing.T) {
	tables := map[string]bool{}
	for _, m := range metric.All() {
		tables[m.Name] = m.Kind == metric.KindTable
	}
	some := 0
	for _, a := range metric.Actions() {
		if runs(a) {
			some++
			if !tables[a.Of] {
				t.Errorf("%s changes things of %q, which is no table", a.Name, a.Of)
			}
		}
	}
	if some < 10 {
		t.Errorf("agents can only run %d actions", some)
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
