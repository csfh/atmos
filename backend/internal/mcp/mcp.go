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

// refused is what an agent may read and not change: who gets in, who the user is, and what other agents and scripts may
// do. Kernel settings are the same for every user of the machine. Nor may it have the microphone or the webcam recorded.
var refused = []string{
	"security.", "accounts.", "tweaks.", "system.", "agents.", "hooks.", "capture.recording_sound", "capture.recording_webcam",
}

// private is what an agent may not even read: variables often hold passwords and keys, reminders are what somebody
// wrote to themselves, the Compose key often types a name or an address, and the weather tells where somebody lives.
var private = []string{"environment.variables", "notifications.reminders", "input.compose", "bar.weather_location"}

// logged is the log of changes, which has values of all of these. An agent gets its own part of it.
const logged = "atmos.changes"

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
			"instructions":    "Reads and changes the settings of this Omarchy desktop. Call list to see their names, then read or set. What there can be several of, such as displays, webcams, graphics cards, and USB devices, has a row for each of its controls in a table: read the table, then use run. changes lists what was changed, and undo takes one of those back.",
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

var word = map[string]any{"type": "string"}

var tools = []any{
	tool("list", "List every setting and reading with its kind, its limits or options, and whether set may change it, and the actions that run may use. Choices without options here have them in what read answers.", true, nil,
		map[string]any{"starts_with": map[string]any{"type": "string", "description": "Only names that start so, such as windows."}}),
	tool("read", "Read settings and readings by name.", true, []string{"names"},
		map[string]any{"names": map[string]any{"type": "array", "items": word}}),
	tool("set", "Change one setting. It answers once the machine has the new value. "+onTrial, false, []string{"name", "value"},
		map[string]any{"name": word, "value": map[string]any{"type": []string{"string", "number", "boolean"}}}),
	tool("run", "Change one of several things, such as a control of a display or a webcam. list has the actions, what each takes, and the table with the rows that they are for. "+
		"An action that takes id and to has them from its table: the id of a row, and a value as text: a number from low to high, on or off, or one of the options, which are lines of a value, a tab, and its name. A row that is locked says what has to be changed first. "+onTrial, false, []string{"action", "with"},
		map[string]any{"action": word, "with": map[string]any{"type": "object", "description": "What the action takes, by name."}}),
	tool("changes", "List the latest changes that were made through Atmos, by anybody, and whether undo can take each of them back.", true, nil,
		map[string]any{"most": map[string]any{"type": "integer", "description": "How many, 20 if left out."}}),
	tool("undo", "Take back one change by its id from changes, also one that waits for the user to keep it. Of several changes to the same thing, the last has to be undone first.", false, []string{"id"},
		map[string]any{"id": word}),
}

const onTrial = "A change that could make the screen, the keyboard or the mouse unusable is taken back after 15 seconds unless the user keeps it in the Atmos window. It is then listed in atmos.trials."

func open(name string) bool {
	return !slices.ContainsFunc(refused, func(start string) bool { return strings.HasPrefix(name, start) })
}

func allowed(m metric.Metric) bool { return m.Write != nil && open(m.Name) }

// runs is whether an agent may use an action: only what can be undone.
func runs(a metric.Action) bool { return a.Back != nil && open(a.Name) }

func call(name string, args map[string]any, ask Ask) (any, error) {
	text := func(key string) string { v, _ := args[key].(string); return v }
	switch name {
	case "list":
		return list(text("starts_with")), nil
	case "read":
		names, ok := args["names"].([]any)
		if !ok || len(names) == 0 {
			return nil, errors.New("read needs names")
		}
		for _, name := range names {
			name, _ := name.(string)
			if slices.Contains(private, name) {
				return nil, fmt.Errorf("%s can hold passwords, keys, personal notes, or where somebody lives, so agents can't read it", name)
			}
			if name == logged {
				return nil, errors.New("use the tool changes for what was changed")
			}
		}
		return ask("metrics.get", map[string]any{"names": names})
	case "set":
		return set(text("name"), args, ask)
	case "run":
		return run(text("action"), args["with"], ask)
	case "changes":
		most := 20
		if v, ok := args["most"].(float64); ok && v >= 1 {
			most = int(v)
		}
		all, err := changes(ask)
		return all[:min(most, len(all))], err
	case "undo":
		all, err := changes(ask)
		if err != nil {
			return nil, err
		}
		i := slices.IndexFunc(all, func(c change) bool { return c.ID == text("id") })
		if i < 0 {
			return nil, fmt.Errorf("there is no change %q that agents can undo. The tool changes lists them", text("id"))
		}
		// atmosd says why when it can't.
		if _, err := ask("actions.run", map[string]any{"key": "atmos.undo", "value": map[string]any{"id": all[i].ID}}); err != nil {
			return nil, err
		}
		return map[string]any{"undone": all[i]}, nil
	}
	return nil, fmt.Errorf("there is no tool %q", name)
}

func list(start string) []any {
	out := []any{}
	for _, m := range metric.All() {
		if !strings.HasPrefix(m.Name, start) || slices.Contains(private, m.Name) || m.Name == logged {
			continue
		}
		row := map[string]any{"name": m.Name, "kind": m.Kind, "can_set": allowed(m)}
		if m.Options != nil {
			row["options"] = m.Options
		}
		if m.Kind == metric.KindLevel {
			row["min"], row["max"], row["step"] = m.Min, m.Max, m.Step
		}
		if m.Unit != (metric.Unit{}) {
			row["unit"] = m.Unit
		}
		if m.Trial {
			row["on_trial"] = true
		}
		out = append(out, row)
	}
	for _, a := range metric.Actions() {
		if !runs(a) || !strings.HasPrefix(a.Name, start) {
			continue
		}
		row := map[string]any{"action": a.Name, "takes": a.Takes}
		if a.Of != "" {
			row["rows_in"] = a.Of
		}
		out = append(out, row)
	}
	return out
}

const trials = "atmos.trials"

func set(name string, args map[string]any, ask Ask) (any, error) {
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
		names := []any{name}
		if m.Trial {
			names = append(names, trials)
		}
		return ask("metrics.get", map[string]any{"names": names})
	}
	return nil, fmt.Errorf("there is no setting %q", name)
}

func run(name string, with any, ask Ask) (any, error) {
	given, ok := with.(map[string]any)
	if !ok {
		return nil, errors.New("run needs with: what the action takes, by name")
	}
	for _, a := range metric.Actions() {
		if a.Name != name {
			continue
		}
		if !runs(a) {
			return nil, fmt.Errorf("%s can only be used by the user, in the Atmos window", name)
		}
		if _, err := ask("actions.run", map[string]any{"key": name, "value": given}); err != nil {
			return nil, err
		}
		names := []any{trials}
		if a.Of != "" {
			names = append(names, a.Of)
		}
		return ask("metrics.get", map[string]any{"names": names})
	}
	return nil, fmt.Errorf("there is no action %q", name)
}

// change is one of the log, as agents see it.
type change struct {
	ID   string `json:"id"`
	When string `json:"when,omitempty"`
	Name string `json:"name"`
	Was  string `json:"was,omitempty"`
	Now  string `json:"now"`
	Undo bool   `json:"undo"`
}

// changes are those of the log that an agent could have made itself, latest first.
func changes(ask Ask) ([]change, error) {
	said, err := ask("metrics.get", map[string]any{"names": []any{logged}})
	if err != nil {
		return nil, err
	}
	body, err := json.Marshal(said)
	if err != nil {
		return nil, err
	}
	var answer struct {
		Readings []struct {
			Reason string   `json:"reason"`
			Rows   []change `json:"rows"`
		} `json:"readings"`
	}
	if err := json.Unmarshal(body, &answer); err != nil {
		return nil, err
	}
	may := map[string]bool{}
	for _, m := range metric.All() {
		may[m.Name] = allowed(m) && !slices.Contains(private, m.Name)
	}
	for _, a := range metric.Actions() {
		may[a.Name] = runs(a)
	}
	out := []change{}
	for _, r := range answer.Readings {
		if r.Reason != "" && len(r.Rows) == 0 {
			return nil, errors.New(r.Reason)
		}
		for _, c := range r.Rows {
			if may[c.Name] {
				out = append(out, c)
			}
		}
	}
	return out, nil
}
