package metric

import (
	"errors"
	"fmt"
	"regexp"
	"slices"
)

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
