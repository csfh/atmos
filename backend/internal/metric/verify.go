package metric

import (
	"fmt"
	"regexp"
	"slices"
)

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
