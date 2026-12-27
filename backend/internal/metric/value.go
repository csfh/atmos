package metric

import (
	"errors"
	"fmt"
	"math"
	"slices"
	"strconv"
	"strings"
	"unicode"
)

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
