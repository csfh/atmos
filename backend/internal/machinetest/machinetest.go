// Package machinetest has machines for tests: the made-up one that the tests of package metrics read, and that one with
// something else on it.
package machinetest

import (
	"encoding/json"
	"fmt"
	"maps"
	"os"
	"path/filepath"
	"runtime"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	_ "github.com/csfh/atmos/backend/internal/metrics" // which columns a table has
)

// Home is the home folder on it.
const Home = "/home/me"

// MadeUp is the made-up machine, with every reading that atmosd has of it.
func MadeUp() machine.Machine {
	_, here, _, _ := runtime.Caller(0)
	return From(filepath.Join(filepath.Dir(here), "../metrics/testdata/expected.json"))
}

// From is the machine with the readings in this file.
func From(file string) machine.Machine {
	text, err := os.ReadFile(file)
	if err != nil {
		panic(err)
	}
	var all map[string]metric.Reading
	if err := json.Unmarshal(text, &all); err != nil {
		panic(err)
	}
	m := machine.Machine{Home: Home, Readings: map[string]metric.Reading{}, Missed: named}
	for name, r := range all {
		r.State, r.At = metric.OK, 1
		if r.Reason != "" {
			r.State = metric.Unavailable
		}
		m = With(m, name, r)
	}
	return m
}

// named fails for a metric that there isn't, such as one with a typing error.
func named(name string) {
	if _, ok := metric.Named(name); !ok {
		panic("there is no metric " + name)
	}
}

// With is the machine with another reading of a metric. What its rows have as JSON becomes what atmosd reads.
func With(m machine.Machine, name string, r metric.Reading) machine.Machine {
	named(name)
	of, _ := metric.Named(name)
	out := machine.Machine{Home: m.Home, Readings: map[string]metric.Reading{name: {}}, Missed: m.Missed}
	maps.Copy(out.Readings, m.Readings)
	r.Name = name
	if r.State == "" {
		r.State, r.At = metric.OK, 1
	}
	for i, row := range r.Rows {
		r.Rows[i] = typed(of, row)
	}
	out.Readings[name] = r
	return out
}

// Value is the machine with another value of a metric that has only one.
func Value(m machine.Machine, name string, v any) machine.Machine {
	return With(m, name, metric.Reading{Values: metric.Values{"": v}})
}

// Table is the machine with these rows in a table.
func Table(m machine.Machine, name string, rows ...metric.Row) machine.Machine {
	return With(m, name, metric.Reading{Rows: rows})
}

// Without is the machine without a metric, because this thing isn't there.
func Without(m machine.Machine, name, thing string) machine.Machine {
	return With(m, name, metric.Reading{State: metric.Unavailable, Reason: "no " + thing, Lacks: thing})
}

// typed is a row with the types that its columns have.
func typed(of metric.Metric, row metric.Row) metric.Row {
	out := metric.Row{}
	maps.Copy(out, row)
	for _, column := range of.Columns {
		v, there := row[column.Name]
		if !there {
			continue
		}
		switch column.Holds() {
		case "list":
			out[column.Name] = as[[]string](v)
		case "options":
			out[column.Name] = as[[]metric.Option](v)
		case "number":
			out[column.Name] = as[float64](v)
		}
	}
	return out
}

func as[T any](v any) T {
	var out T
	text, err := json.Marshal(v)
	if err == nil {
		err = json.Unmarshal(text, &out)
	}
	if err != nil {
		panic(fmt.Errorf("%v: %w", v, err))
	}
	return out
}
