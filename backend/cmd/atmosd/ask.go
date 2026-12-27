package main

import (
	"bufio"
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"strings"

	"github.com/csfh/atmos/backend/internal/wire"
)

// askDaemon asks the running atmosd one thing.
func askDaemon(socket, op string, fields map[string]any) (any, error) {
	conn, err := dial(socket)
	if err != nil {
		return nil, errors.New("Atmos is not running. Start it with `atmos service start`")
	}
	defer conn.Close()
	fields["id"], fields["op"] = 1, op
	message, err := wire.Encode(fields)
	if err != nil {
		return nil, err
	}
	if _, err := conn.Write(message); err != nil {
		return nil, err
	}
	var answer struct {
		Event  string `json:"event"`
		OK     bool   `json:"ok"`
		Result any    `json:"result"`
		Error  struct {
			Message string `json:"message"`
		} `json:"error"`
	}
	for messages, first := bufio.NewReader(conn), true; first || answer.Event != ""; first = false {
		answer.Event = ""
		body, err := wire.Read(messages) // atmosd says hello first
		if err != nil {
			return nil, fmt.Errorf("atmosd hung up: %w", err)
		}
		if err := wire.Decode(body, &answer); err != nil {
			return nil, err
		}
	}
	if !answer.OK {
		return nil, errors.New(answer.Error.Message)
	}
	return wire.Plain(answer.Result), nil
}

// askOnce sends one request, such as metrics.set '{"key": "audio.muted", "value": true}'.
func askOnce(socket string, args []string) error {
	fields := map[string]any{}
	switch len(args) {
	case 1:
	case 2:
		v, err := wire.JSON(json.NewDecoder(strings.NewReader(args[1])))
		if err != nil {
			return err
		}
		given, ok := v.(map[string]any)
		if !ok {
			return errors.New("the fields go in a JSON object")
		}
		fields = given
	default:
		return errors.New("usage: atmosd ask OP [JSON]")
	}
	result, err := askDaemon(socket, args[0], fields)
	if err == nil {
		printJSON(result)
	}
	return err
}

func printJSON(v any) {
	enc := json.NewEncoder(os.Stdout)
	enc.SetIndent("", "  ")
	_ = enc.Encode(v)
}
