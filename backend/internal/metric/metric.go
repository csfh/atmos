// Package metric is the engine behind everything atmosd reports. Each thing is declared once by
// registering a Definition: its name, when to read it, the callback that reads it and what to
// keep. Scheduling, sharing reads, failures, history and delivery happen here.
//
// The definitions are in package metrics.
package metric

import (
	"crypto/sha256"
	"encoding/json"
	"errors"
	"fmt"
	"math"
	"regexp"
	"slices"
	"sort"
	"time"
)

// Metric is what the engine runs. Definitions become one when they are registered.
type Metric struct {
	Name    string
	Kind    Kind
	Unit    Unit // Timeseries and Level
	When    Source
	Read    Reader
	Keep    Keep
	Options []string // Choice
	Min     float64  // Level
	Max     float64
	Columns []Column // Table
	Key     string
}

var registered = map[string]Metric{}

// Register adds a definition. It panics on a bad one, so atmosd can't start with it.
func Register(d Definition) {
	m := d.metric()
	if err := Check(m); err != nil {
		panic(err)
	}
	if _, taken := registered[m.Name]; taken {
		panic(fmt.Errorf("metric %q: registered twice", m.Name))
	}
	registered[m.Name] = m
}

// All returns the registered metrics by name.
func All() []Metric {
	out := make([]Metric, 0, len(registered))
	for _, m := range registered {
		out = append(out, m)
	}
	sort.Slice(out, func(i, j int) bool { return out[i].Name < out[j].Name })
	return out
}

const word = `[a-z][a-z0-9]*(_[a-z0-9]+)*`

var (
	validName   = regexp.MustCompile(`^` + word + `(\.` + word + `)+$`)
	validColumn = regexp.MustCompile(`^` + word + `$`)
)

// Check says what is wrong with a metric.
func Check(m Metric) error {
	if err := m.check(); err != nil {
		return fmt.Errorf("metric %q: %w", m.Name, err)
	}
	return nil
}

func (m Metric) check() error {
	if !validName.MatchString(m.Name) {
		return errors.New("a name is lower-case words joined by dots, such as cpu.usage")
	}
	if m.Read.start == nil {
		return errors.New("no callback")
	}
	if m.Kind != KindFact {
		if m.When == nil {
			return errors.New("nothing says when to read it")
		}
		if b, ok := m.When.(beat); ok && b <= 0 {
			return errors.New("no interval")
		}
		if s, ok := m.When.(Service); ok && s == "" {
			return errors.New("no service")
		}
		if err := m.Keep.check(m.Beat()); err != nil {
			return err
		}
	}
	switch m.Kind {
	case KindTimeseries, KindLevel:
		switch {
		case m.Unit == Unit{}:
			return errors.New("no unit")
		case m.Read.way == share && m.Unit != Percent:
			return fmt.Errorf("Share gives percent, not %v", m.Unit)
		case m.Read.way == rate && !m.Unit.rate:
			return fmt.Errorf("Rate gives a per-second unit, not %v", m.Unit)
		case m.Kind == KindLevel && !(m.Max > m.Min):
			return errors.New("Max must be above Min")
		}
	case KindChoice:
		if len(m.Options) < 2 || slices.Contains(m.Options, "") || repeats(m.Options) {
			return errors.New("needs at least two different options")
		}
	case KindTable:
		return m.checkColumns()
	}
	return nil
}

func (m Metric) checkColumns() error {
	names := make([]string, len(m.Columns))
	keyed := false
	for i, c := range m.Columns {
		names[i] = c.Name
		if !validColumn.MatchString(c.Name) {
			return fmt.Errorf("a column is lower-case words, not %q", c.Name)
		}
		keyed = keyed || c.Name == m.Key && c.holds == text && !c.MayBeMissing
	}
	if repeats(names) {
		return errors.New("two columns have the same name")
	}
	if !keyed {
		return errors.New("Key must name a text column that every row has")
	}
	return nil
}

func repeats(s []string) bool {
	seen := map[string]bool{}
	for _, v := range s {
		if seen[v] {
			return true
		}
		seen[v] = true
	}
	return false
}

// Beat is how often the metric is read on a clock, or 0 when something else says when.
func (m Metric) Beat() time.Duration {
	b, _ := m.When.(beat)
	return time.Duration(b)
}

// holds is the type of the metric's values.
func (m Metric) holds() holds {
	switch m.Kind {
	case KindToggle:
		return flag
	case KindChoice, KindFact:
		return text
	}
	return number
}

// verify refuses a sample that isn't what the definition says, so nothing odd reaches a window.
func (m Metric) verify(s sample) error {
	if m.Kind == KindTable {
		return m.verifyRows(s.rows)
	}
	for key, v := range s.values {
		if err := m.holds().verify(v); err != nil {
			return fmt.Errorf("the callback returned %v for %q: %w", v, key, err)
		}
		if m.Kind == KindChoice && !slices.Contains(m.Options, v.(string)) {
			return fmt.Errorf("%q is not one of its options", v)
		}
	}
	return nil
}

func (m Metric) verifyRows(rows []Row) error {
	seen := map[any]bool{}
	for _, row := range rows {
		known := 0
		for _, c := range m.Columns {
			v, ok := row[c.Name]
			if !ok {
				if !c.MayBeMissing {
					return fmt.Errorf("a row has no %s", c.Name)
				}
				continue
			}
			known++
			if err := c.holds.verify(v); err != nil {
				return fmt.Errorf("%s is %v: %w", c.Name, v, err)
			}
		}
		if known != len(row) {
			return fmt.Errorf("a row has a column that is not declared: %v", row)
		}
		if seen[row[m.Key]] {
			return fmt.Errorf("two rows have the %s %v", m.Key, row[m.Key])
		}
		seen[row[m.Key]] = true
	}
	return nil
}

// holds is what type a value has.
type holds int

const (
	number holds = iota
	flag
	text
)

func (h holds) verify(v any) error {
	switch v := v.(type) {
	case float64:
		if h == number && !math.IsNaN(v) && !math.IsInf(v, 0) {
			return nil
		}
	case bool:
		if h == flag {
			return nil
		}
	case string:
		if h == text {
			return nil
		}
	}
	return errors.New("not " + [...]string{"a finite number", "true or false", "text"}[h])
}

func (h holds) String() string { return [...]string{"number", "flag", "text"}[h] }

// Fingerprint identifies what the window was generated from, so it can tell when the atmosd it
// reached was built from other definitions.
func Fingerprint(all []Metric) string {
	h := sha256.New()
	fmt.Fprintln(h, "wire 2")
	for _, m := range all {
		fmt.Fprintln(h, m.Name, m.Kind, m.Unit, m.Beat(), m.Options, m.Min, m.Max, m.Columns)
	}
	return fmt.Sprintf("%x", h.Sum(nil)[:6])
}

// MarshalJSON describes the metric to a client that wasn't generated from the definitions.
func (m Metric) MarshalJSON() ([]byte, error) {
	out := map[string]any{"name": m.Name, "kind": m.Kind}
	if m.Unit != (Unit{}) {
		out["unit"] = m.Unit.id
	}
	switch when := m.When.(type) {
	case beat:
		out["everyMs"] = time.Duration(when).Milliseconds()
	case Service:
		out["on"] = string(when)
	}
	if m.Kind != KindFact && m.Kind != KindTable {
		out["keep"] = m.Keep
	}
	if m.Options != nil {
		out["options"] = m.Options
	}
	if m.Kind == KindLevel {
		out["min"], out["max"] = m.Min, m.Max
	}
	if m.Columns != nil {
		out["columns"], out["key"] = m.Columns, m.Key
	}
	return json.Marshal(out)
}
