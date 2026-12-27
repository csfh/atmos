// Package terminal is `atmos` as it is typed in a terminal: what a command does, and what to print. The program itself
// only passes on the one and prints the other.
package terminal

import (
	"context"
	"errors"
	"slices"
	"strings"
	"time"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
)

// Atmosd is what the commands work with.
type Atmosd struct {
	Metrics []metric.Metric
	Engine  *metric.Engine
	Store   *metric.Store
	// Home is the folder that paths are written from with a tilde.
	Home string
}

// Printed is what to print. Then is the command that does it, for one that only told what it would do: it is for once
// somebody has agreed.
type Printed struct {
	Lines []string `json:"lines"`
	Then  []string `json:"then,omitempty"`
}

// readWithin is how long a command waits for a first reading.
const readWithin = 5 * time.Second

// commands are all that there are, by the first word.
var commands = map[string]func(Atmosd, context.Context, []string) (Printed, error){
	"list":    Atmosd.list,
	"get":     Atmosd.get,
	"history": Atmosd.history,
	"set":     Atmosd.set,
	"run":     Atmosd.run,
	"log":     Atmosd.log,
	"undo":    turn((*metric.Engine).Undo),
	"redo":    turn((*metric.Engine).Redo),
	"keep":    turn((*metric.Engine).Keep),
	"reset":   Atmosd.reset,
}

// Run does what is typed.
func (a Atmosd) Run(ctx context.Context, typed []string) (Printed, error) {
	if len(typed) > 0 {
		if command, ok := commands[typed[0]]; ok {
			return command(a, ctx, typed[1:])
		}
	}
	return Printed{}, metric.Misasked(errors.New("there is no command " + strings.Join(typed, " ")))
}

// said are lines to print.
func said(lines ...string) Printed { return Printed{Lines: lines} }

// read are the readings with these names, once each had time to come.
func (a Atmosd) read(ctx context.Context, names ...string) ([]metric.Reading, error) {
	ctx, cancel := context.WithTimeout(ctx, readWithin)
	defer cancel()
	return a.Engine.Get(ctx, names)
}

// rows are those of a table, or why there are none.
func (a Atmosd) rows(ctx context.Context, table string) ([]metric.Row, error) {
	readings, err := a.read(ctx, table)
	if err != nil {
		return nil, err
	}
	if r := readings[0]; r.State != metric.OK {
		return nil, errors.New(r.Reason)
	}
	return readings[0].Rows, nil
}

// named is the setting or reading with this name. What can be changed is called a setting.
func (a Atmosd) named(name string) (metric.Metric, error) {
	at := slices.IndexFunc(a.Metrics, func(m metric.Metric) bool { return m.Name == name })
	if at < 0 {
		return metric.Metric{}, metric.Misasked(errors.New("there is no setting called " + name + ". See `atmos list`"))
	}
	return a.Metrics[at], nil
}

// machine is all that is known for names. Apps are called by their identifiers.
func (a Atmosd) machine() machine.Machine { return machine.Machine{Home: a.Home} }
