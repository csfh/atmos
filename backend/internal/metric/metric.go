// Package metric is the engine behind everything atmosd reports. Each thing is declared once by
// registering a Definition: its name, when to read it, the callback that reads it and what to
// keep. Scheduling, sharing reads, failures, history and delivery happen here.
//
// The definitions are in package metrics.
package metric

import (
	"crypto/sha256"
	"errors"
	"fmt"
	"math"
	"regexp"
	"slices"
	"sort"
	"strconv"
	"strings"
	"time"
	"unicode"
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

var registered = map[string]Metric{}

// Register adds a definition. It panics on a bad one, so atmosd can't start with it.
func Register(d Definition) {
	m := d.metric()
	if err := validate(m); err != nil {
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

// validate says what is wrong with a metric.
func validate(m Metric) error {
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
		if err := m.checkWhen(); err != nil {
			return err
		}
	}
	switch m.Kind {
	case KindTimeseries, KindLevel:
		return m.checkUnit()
	case KindChoice:
		return m.checkOptions()
	case KindTable:
		return m.checkColumns()
	}
	return nil
}

// checkWhen is about when it is read, and how long that is kept.
func (m Metric) checkWhen() error {
	if m.When == nil {
		return errors.New("nothing says when to read it")
	}
	switch when := m.When.(type) {
	case beat:
		if when <= 0 {
			return errors.New("no interval")
		}
	case *teller:
		if when.every <= 0 || len(when.files) == 0 && (when.about == nil || when.name == "") {
			return errors.New("it needs an interval, and a program or files that tell of it")
		}
	case Service:
		if when == "" {
			return errors.New("no service")
		}
	}
	if err := m.Keep.check(m.Beat()); err != nil {
		return err
	}
	if m.Beat() > 0 && m.Keep.changes > 0 {
		return errors.New("keeping changes would read it all day: use NoHistory, or a Service that says when it changes")
	}
	return nil
}

func (m Metric) checkUnit() error {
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
	return nil
}

func (m Metric) checkOptions() error {
	if m.Find != nil && m.Options == nil {
		return nil
	}
	if m.Find != nil || len(m.Options) < 2 || slices.Contains(m.Options, "") || repeats(m.Options) {
		return errors.New("needs either two different options or more, or a way to find them")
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

// holds is the type of the metric's values.
func (m Metric) holds() holds {
	switch m.Kind {
	case KindToggle:
		return flag
	case KindChoice, KindText, KindFact:
		return text
	}
	return number
}

// oneWord is what a value looks like that was set elsewhere. A command that fails says more than that.
var oneWord = regexp.MustCompile(`^[\w-]{1,32}$`)

// verify refuses a sample that isn't what the definition says, so nothing odd reaches a window.
func (m Metric) verify(s sample) error {
	if m.Kind == KindTable {
		return m.verifyRows(s.rows)
	}
	for key, v := range s.values {
		if err := m.holds().verify(v); err != nil {
			return fmt.Errorf("the callback returned %v for %q: %w", v, key, err)
		}
		if m.Options != nil && !slices.Contains(m.Options, v.(string)) && !(m.Others && oneWord.MatchString(v.(string))) {
			return fmt.Errorf("%q is not one of the options", v)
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

// writes is whether a value is of the kind that it can be written. It needn't be one that can be chosen: what was
// there before can be put back, whoever wrote it.
func (m Metric) writes(v any) error {
	if m.Write == nil {
		return fmt.Errorf("%s can't be changed", m.Name)
	}
	if err := m.holds().verify(v); err != nil {
		return fmt.Errorf("%v is %w", v, err)
	}
	return nil
}

// accept checks a value that a client wants to set, and rounds a Level to its step.
func (m Metric) accept(v any) (any, error) {
	if err := m.writes(v); err != nil {
		return nil, err
	}
	switch m.Kind {
	case KindLevel:
		n := v.(float64)
		if slices.Contains(m.Also, n) {
			return n, nil
		}
		if n < m.Min || n > m.Max {
			return nil, fmt.Errorf("the value must be from %v to %v", m.Min, m.Max)
		}
		// Not every range ends on a step. Through text, so that 0.1 steps don't gather noise.
		n = min(m.Min+math.Round((n-m.Min)/m.Step)*m.Step, m.Max)
		n, _ = strconv.ParseFloat(strconv.FormatFloat(n, 'f', 6, 64), 64)
		return n, nil
	case KindChoice:
		if m.Options != nil && !slices.Contains(m.Options, v.(string)) {
			return nil, fmt.Errorf("%q is not one of the options", v)
		}
	case KindText:
		text := v.(string)
		if strings.ContainsFunc(text, unicode.IsControl) {
			return nil, errors.New("enter a single line of text")
		}
		if m.Check != nil {
			return v, m.Check(text)
		}
	}
	return v, nil
}

// wanted is an accepted value in the form that the machine has it in.
func (m Metric) wanted(h *Host, v any) (any, error) {
	v, err := m.accept(v)
	if err != nil {
		return nil, About("value", err)
	}
	if m.Form == nil {
		return v, nil
	}
	return m.Form(h, v.(string)), nil
}

// same is whether the machine took the value.
func (m Metric) same(want, got any) bool {
	a, ok := want.(float64)
	b, also := got.(float64)
	if ok && also {
		return math.Abs(a-b) <= m.Step/2
	}
	return want == got
}

// holds is what type a value has.
type holds int

const (
	number holds = iota
	flag
	text
	list
	options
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
	// One without anything in it is empty and not nil, which a client would get as nothing.
	case []string:
		if h == list && v != nil {
			return nil
		}
	case []Option:
		if h == options && v != nil {
			return nil
		}
	}
	return errors.New("not " + [...]string{"a finite number", "true or false", "text", "a list", "a list of options"}[h])
}

func (h holds) String() string { return [...]string{"number", "flag", "text", "list", "options"}[h] }

// Fingerprint identifies what the window was generated from, so it can tell when the atmosd it
// reached was built from other definitions.
func Fingerprint(all []Metric) string {
	h := sha256.New()
	fmt.Fprintln(h, "wire 4")
	for _, m := range all {
		fmt.Fprintln(h, m.Name, m.Kind, m.Unit, m.Beat(), m.Options, m.Min, m.Max, m.Step, m.Columns, m.Write != nil, m.Trial, m.Keep.Span(), m.Without, m.Folder)
		if m.Usual != nil {
			fmt.Fprintln(h, *m.Usual)
		}
	}
	for _, a := range Actions() {
		fmt.Fprintln(h, a.Name, a.Takes)
	}
	return fmt.Sprintf("%x", h.Sum(nil)[:6])
}

// New is the metric of one definition, for a test that needs it without registering it.
func New(d Definition) Metric { return d.metric() }
