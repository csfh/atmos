// Package mcp lets coding agents read and change all that the window can. The protocol is JSON-RPC, one message per
// line, and what it asks for goes to the running atmosd.
package mcp

import (
	"bufio"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"slices"
	"strings"
	"time"
)

const newest = "2025-06-18"

var spoken = []string{"2024-11-05", "2025-03-26", newest}

// Ask sends one request to atmosd and returns its result.
type Ask func(op string, fields map[string]any) (any, error)

type request struct {
	ID     json.RawMessage `json:"id"`
	Method string          `json:"method"`
	Params struct {
		ProtocolVersion string `json:"protocolVersion"`
		Name            string `json:"name"`
		Arguments       given  `json:"arguments"`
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
			"instructions":    instructions,
		}, nil
	case "ping":
		return map[string]any{}, nil
	case "tools/list":
		shown := make([]any, len(tools))
		for i, t := range tools {
			shown[i] = t.shown()
		}
		return map[string]any{"tools": shown}, nil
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

func call(name string, args given, ask Ask) (any, error) {
	i := slices.IndexFunc(tools, func(t tool) bool { return t.name == name })
	if i < 0 {
		return nil, fmt.Errorf("there is no tool %q", name)
	}
	for _, need := range tools[i].needs {
		if args[need] == nil {
			return nil, fmt.Errorf("%s needs %s", name, need)
		}
	}
	return tools[i].call(args, ask)
}

// given is what a tool is called with.
type given map[string]any

func (g given) text(name string) string { v, _ := g[name].(string); return v }

// list is what atmosd has by names that start so, without the columns of tables: a row shows them.
func list(args given, ask Ask) (any, error) {
	said, err := ask("metrics.list", map[string]any{})
	if err != nil {
		return nil, err
	}
	all, _ := said.(map[string]any)
	out := map[string]any{}
	for _, kind := range []string{"metrics", "actions"} {
		found := []any{}
		rows, _ := all[kind].([]any)
		for _, row := range rows {
			row, _ := row.(map[string]any)
			if name, _ := row["name"].(string); strings.HasPrefix(name, args.text("starts_with")) {
				delete(row, "columns")
				found = append(found, row)
			}
		}
		out[kind] = found
	}
	return out, nil
}

// changes are the latest ones, as rows of atmos.changes.
func changes(args given, ask Ask) (any, error) {
	said, err := ask("metrics.get", map[string]any{"names": []any{"atmos.changes"}})
	if err != nil {
		return nil, err
	}
	answer, _ := said.(map[string]any)
	readings, _ := answer["readings"].([]any)
	if len(readings) != 1 {
		return nil, errors.New("atmosd didn't list the changes")
	}
	reading, _ := readings[0].(map[string]any)
	if why, _ := reading["reason"].(string); why != "" {
		return nil, errors.New(why)
	}
	rows, _ := reading["rows"].([]any)
	most := 20
	if v, ok := args["most"].(float64); ok && v >= 1 {
		most = int(v)
	}
	return map[string]any{"changes": rows[:min(most, len(rows))]}, nil
}

// history is how a reading went, up to now.
func history(args given, ask Ask) (any, error) {
	number := func(name string, usual float64) float64 {
		if v, ok := args[name].(float64); ok && v > 0 {
			return v
		}
		return usual
	}
	now := time.Now()
	since := now.Add(-time.Duration(number("hours", 24) * float64(time.Hour)))
	return ask("metrics.history", map[string]any{
		"names": []any{args.text("name")}, "since": since.UnixMilli(), "until": now.UnixMilli(), "points": max(1, int(number("points", 24))),
	})
}

// asks is a tool that is one request to atmosd, with what the tool is given under the names that atmosd has for that.
func asks(op string, fields map[string]string) func(given, Ask) (any, error) {
	return func(args given, ask Ask) (any, error) {
		with := map[string]any{}
		for field, name := range fields {
			if v, ok := args[name]; ok {
				with[field] = v
			}
		}
		result, err := ask(op, with)
		if done, ok := result.(map[string]any); ok && err == nil && len(done) == 0 {
			return map[string]any{"said": "Done. Nothing in the list of changes is different."}, nil
		}
		return result, err
	}
}
