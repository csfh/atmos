package view

import (
	"fmt"
	"maps"
	"math"
	"slices"
	"strconv"
	"strings"
)

// Call is something for atmosd to do, as a client asks for it.
type Call struct {
	// Op is the operation, and Name the setting, the action or the change that it is about.
	Op   string `json:"op"`
	Name string `json:"name,omitempty"`
	// Value is what to set a setting to, or the arguments of an action by their names.
	Value any `json:"value,omitempty"`
	// Key tells it apart from the same on another item. Progress goes by it.
	Key string `json:"key"`
}

// Args are the arguments of an action.
type Args map[string]any

// Run is an action with its arguments, on what its key adds to the name of the action.
func Run(action string, args Args, on ...string) Call {
	return Call{Op: "actions.run", Name: action, Value: args, Key: strings.Join(append([]string{action}, on...), " ")}
}

// Set is a setting with what to set it to.
func Set(metric string, value any) Call {
	return Call{Op: "metrics.set", Name: metric, Value: value, Key: metric}
}

// With is the same call with one more argument.
func (c Call) With(name string, value any) Call {
	args, _ := c.Value.(Args)
	args = maps.Clone(args)
	if args == nil {
		args = Args{}
	}
	args[name] = value
	c.Value = args
	return c
}

// Arg is one of the arguments as text, or empty if it has none of this name.
func (c Call) Arg(name string) string {
	args, _ := c.Value.(Args)
	if args[name] == nil {
		return ""
	}
	return fmt.Sprint(args[name])
}

// String is for whoever reads a failed test.
func (c Call) String() string {
	args, _ := c.Value.(Args)
	said := []string{c.Name}
	for _, name := range slices.Sorted(maps.Keys(args)) {
		value := fmt.Sprint(args[name])
		if number, ok := args[name].(float64); ok && math.Abs(number) >= 1e6 {
			value = strconv.FormatFloat(number, 'f', 1, 64) // not in powers of ten, which nobody can compare
		}
		said = append(said, name+"="+value)
	}
	return strings.Join(said, " ")
}
