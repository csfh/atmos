// Package mcp lets coding agents read and change all that the window can. The protocol is JSON-RPC, one message per
// line, and what it asks for goes to the running atmosd.
package mcp

import (
	"bufio"
	"encoding/json"
	"fmt"
	"io"
	"slices"
	"strings"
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
