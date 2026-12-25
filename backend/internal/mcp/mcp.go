// Package mcp lets coding agents read and change settings. The protocol is JSON-RPC, one message
// per line, and what it asks for goes to the running atmosd.
package mcp

import (
	"bufio"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/metric"
)

const newest = "2025-06-18"

var spoken = []string{"2024-11-05", "2025-03-26", newest}

// refused is what an agent may read and not change: who gets in, and who the user is. Kernel
// settings are the same for every user of the machine. Nor may it have the microphone or the webcam recorded.
var refused = []string{"security.", "accounts.", "tweaks.", "system.", "capture.recording_sound", "capture.recording_webcam"}

// private is what an agent may not even read: variables often hold passwords and keys, reminders are what somebody
// wrote to themselves, the Compose key often types a name or an address, and the weather tells where somebody lives.
var private = []string{"environment.variables", "notifications.reminders", "input.compose", "bar.weather_location"}

// Ask sends one request to atmosd and returns its result.
type Ask func(op string, fields map[string]any) (any, error)

type request struct {
	ID     json.RawMessage `json:"id"`
	Method string          `json:"method"`
	Params struct {
		ProtocolVersion string         `json:"protocolVersion"`
		Name            string         `json:"name"`
		Arguments       map[string]any `json:"arguments"`
	} `json:"params"`
}

// Serve answers until in ends.
func Serve(in io.Reader, out io.Writer, version string, ask Ask) error {
	lines := bufio.NewScanner(in)
	lines.Buffer(nil, 4<<20)
	answers := json.NewEncoder(out)
	for lines.Scan() {
		if strings.TrimSpace(lines.Text()) == "" {
			continue
		}
		var r request
		reply := map[string]any{"jsonrpc": "2.0", "id": nil}
		if err := json.Unmarshal(lines.Bytes(), &r); err != nil {
			reply["error"] = map[string]any{"code": -32700, "message": "that is not JSON-RPC: " + err.Error()}
		} else if r.ID == nil { // a notification
			continue
		} else {
			reply["id"] = r.ID
			if result, err := r.answer(version, ask); err != nil {
				reply["error"] = map[string]any{"code": -32601, "message": err.Error()}
			} else {
				reply["result"] = result
			}
		}
		if err := answers.Encode(reply); err != nil {
			return err
		}
	}
	return lines.Err()
}

func (r request) answer(version string, ask Ask) (any, error) {
	switch r.Method {
	case "initialize":
		speak := newest
		if slices.Contains(spoken, r.Params.ProtocolVersion) {
			speak = r.Params.ProtocolVersion
		}
		return map[string]any{
			"protocolVersion": speak,
			"capabilities":    map[string]any{"tools": map[string]any{}},
			"serverInfo":      map[string]any{"name": "atmos", "version": version},
			"instructions":    "Reads and changes the settings of this Omarchy desktop. Call list to see their names, then read or set.",
		}, nil
	case "ping":
		return map[string]any{}, nil
	case "tools/list":
		return map[string]any{"tools": tools}, nil
	case "tools/call":
		result, err := call(r.Params.Name, r.Params.Arguments, ask)
		if err != nil {
			return map[string]any{"content": text(err.Error()), "isError": true}, nil
		}
		body, err := json.Marshal(result)
		return map[string]any{"content": text(string(body))}, err
	}
	return nil, fmt.Errorf("there is no method %s", r.Method)
}

func text(s string) []any { return []any{map[string]any{"type": "text", "text": s}} }

func tool(name, about string, reads bool, needs []string, properties map[string]any) map[string]any {
	schema := map[string]any{"type": "object", "properties": properties}
	if needs != nil {
		schema["required"] = needs
	}
	return map[string]any{
		"name": name, "description": about, "inputSchema": schema,
		"annotations": map[string]any{"readOnlyHint": reads, "destructiveHint": false},
	}
}

var tools = []any{
	tool("list", "List every setting and reading with its kind, its limits or options, and whether set may change it.", true, nil,
		map[string]any{"starts_with": map[string]any{"type": "string", "description": "Only names that start so, such as windows."}}),
	tool("read", "Read settings and readings by name.", true, []string{"names"},
		map[string]any{"names": map[string]any{"type": "array", "items": map[string]any{"type": "string"}}}),
	tool("set", "Change one setting. It answers once the machine has the new value. A change that could make the screen, the keyboard or the mouse unusable is taken back after 15 seconds unless the user keeps it in the Atmos window.", false, []string{"name", "value"},
		map[string]any{"name": map[string]any{"type": "string"}, "value": map[string]any{"type": []string{"string", "number", "boolean"}}}),
}

func allowed(m metric.Metric) bool {
	return m.Write != nil && !slices.ContainsFunc(refused, func(start string) bool { return strings.HasPrefix(m.Name, start) })
}

func call(name string, args map[string]any, ask Ask) (any, error) {
	switch name {
	case "list":
		start, _ := args["starts_with"].(string)
		out := []any{}
		for _, m := range metric.All() {
			if !strings.HasPrefix(m.Name, start) || slices.Contains(private, m.Name) {
				continue
			}
			row := map[string]any{"name": m.Name, "kind": m.Kind, "can_set": allowed(m)}
			if m.Options != nil {
				row["options"] = m.Options
			}
			if m.Kind == metric.KindLevel {
				row["min"], row["max"], row["step"] = m.Min, m.Max, m.Step
			}
			out = append(out, row)
		}
		return out, nil
	case "read":
		names, ok := args["names"].([]any)
		if !ok || len(names) == 0 {
			return nil, errors.New("read needs names")
		}
		for _, name := range names {
			if name, _ := name.(string); slices.Contains(private, name) {
				return nil, fmt.Errorf("%s can hold passwords, keys, personal notes, or where somebody lives, so agents can't read it", name)
			}
		}
		return ask("metrics.get", map[string]any{"names": names})
	case "set":
		name, _ := args["name"].(string)
		value, ok := args["value"]
		if !ok {
			return nil, errors.New("set needs a value")
		}
		for _, m := range metric.All() {
			if m.Name != name {
				continue
			}
			if !allowed(m) {
				return nil, fmt.Errorf("%s can only be changed by the user, in the Atmos window", name)
			}
			if _, err := ask("metrics.set", map[string]any{"key": name, "value": value}); err != nil {
				return nil, err
			}
			return ask("metrics.get", map[string]any{"names": []any{name}})
		}
		return nil, fmt.Errorf("there is no setting %q", name)
	}
	return nil, fmt.Errorf("there is no tool %q", name)
}
