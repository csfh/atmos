// Package metric is the engine behind everything atmosd reports. Each thing is declared once by
// registering a Definition: its name, when to read it, the callback that reads it and what to
// keep. Scheduling, sharing reads, failures, history and delivery happen here.
//
// The definitions are in package metrics.
package metric

import "time"

// Metric is what the engine runs. Definitions become one when they are registered.
type Metric struct {
	Name    string
	Kind    Kind
	Unit    Unit // Timeseries and Level
	When    Source
	Read    Reader
	Keep    Keep
	Options []string // Choice
	Find    func(*Host) ([]Option, error)
	Called  func(string) string
	Min     float64 // Level
	Max     float64
	Step    float64
	Also    []float64
	Usual   *float64
	// Write changes it, given a value that accept has passed. nil when it can only be read.
	Write   func(*Host, any) error
	Trial   Trial
	Others  bool
	Check   func(string) error // Text
	Form    func(*Host, string) string
	Without string   // Text and Fact
	Folder  bool     // Text
	Columns []Column // Table
	Key     string
	Within  time.Duration
	Follows string
}

// Beat is how often the metric is read on a clock, or 0 when something else says when.
func (m Metric) Beat() time.Duration {
	switch when := m.When.(type) {
	case beat:
		return time.Duration(when)
	case *teller:
		return when.every
	}
	return 0
}

// Clock is Beat for what goes on being read that often. Beat is also how often to read what is told of while
// nobody tells.
func (m Metric) Clock() time.Duration {
	if t, told := m.When.(*teller); told && !t.partly {
		return 0
	}
	return m.Beat()
}
