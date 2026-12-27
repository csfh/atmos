package mcp

import (
	"errors"
	"fmt"
	"slices"
	"strings"
	"time"
)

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
