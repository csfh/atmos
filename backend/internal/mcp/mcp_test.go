package mcp

import (
	"bytes"
	"encoding/json"
	"strings"
	"testing"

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
		{"run", `{}`, "no tool"},
	} {
		if got := call(c.tool, c.args); !strings.Contains(got, c.want) || strings.Contains(got, "isError") == (c.want == "done") {
			t.Errorf("%s %s answered %s", c.tool, c.args, got)
		}
	}
	want := []string{
		`metrics.get {"names":["cpu.usage"]}`,
		`metrics.set {"key":"windows.border","value":3}`,
		`metrics.get {"names":["windows.border"]}`,
	}
	if strings.Join(asked, "\n") != strings.Join(want, "\n") {
		t.Errorf("atmosd was asked %q", asked)
	}
	if list := call("list", `{"starts_with":"environment"}`); strings.Contains(list, "environment.variables") {
		t.Errorf("the list offers variables: %s", list)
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
