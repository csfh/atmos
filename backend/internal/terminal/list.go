package terminal

import (
	"context"
	"errors"
	"fmt"
	"slices"
	"strconv"
	"strings"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/search"
)

// list is what there is to read, set and run, of which a part can be asked for: `atmos list night light`.
func (a Atmosd) list(ctx context.Context, words []string) (Printed, error) {
	asked := strings.Join(words, " ")
	of := search.Names(a.Metrics, asked)
	if len(of.Metrics)+len(of.Actions) == 0 {
		return Printed{}, metric.Misasked(errors.New("nothing begins with " + asked + ", and a search finds nothing either"))
	}
	var settings, readings, actions []string
	for _, m := range of.Metrics {
		if m.Write == nil {
			readings = append(readings, "  "+m.Name)
			continue
		}
		offered, err := a.offered(ctx, m, asked != "")
		if err != nil {
			return Printed{}, err
		}
		settings = append(settings, fmt.Sprintf("  %-34s %s", m.Name, holds(m, offered)))
	}
	for _, action := range of.Actions {
		actions = append(actions, strings.TrimRight("  "+action.Name+" "+takes(action), " "))
	}
	return said(slices.Concat(
		section("Settings, for `atmos get NAME` and `atmos set NAME VALUE`", settings),
		section("Readings, for `atmos get NAME`", readings),
		section("Actions, for `atmos run NAME`", actions),
	)...), nil
}

func section(title string, lines []string) []string {
	if len(lines) == 0 {
		return nil
	}
	return slices.Concat([]string{title + ":", ""}, lines, []string{""})
}

// offered is what the menu of a setting has on this machine. That is only known by looking, which takes a moment: it is
// done for few.
func (a Atmosd) offered(ctx context.Context, m metric.Metric, look bool) ([]string, error) {
	if m.Kind != metric.KindChoice || m.Options != nil || !look {
		return nil, nil
	}
	readings, err := a.read(ctx, m.Name)
	if err != nil {
		return nil, err
	}
	var all []string
	for _, option := range readings[0].Options {
		all = append(all, option.Value)
	}
	return all, nil
}

// holds is what a setting can be.
func holds(m metric.Metric, offered []string) string {
	number := func(v float64) string { return strconv.FormatFloat(v, 'f', -1, 64) }
	switch {
	case m.Kind == metric.KindToggle:
		return "on or off"
	case m.Kind == metric.KindLevel:
		return strings.TrimSpace(number(m.Min) + " to " + number(m.Max) + " " + m.Unit.String())
	case m.Options != nil:
		return strings.Join(m.Options, ", ")
	case len(offered) > 0:
		return strings.Join(offered, ", ")
	case m.Kind == metric.KindChoice:
		return "see `atmos list " + m.Name + "`"
	}
	return "text"
}

// takes is what an action takes, as it is typed.
func takes(a metric.Action) string {
	var all []string
	for _, c := range a.Takes {
		one := c.Name + "=TEXT"
		switch c.Holds() {
		case "flag":
			one = c.Name + "=on|off"
		case "number":
			one = c.Name + "=NUMBER"
		}
		if c.MayBeMissing {
			one = "[" + one + "]"
		}
		all = append(all, one)
	}
	return strings.Join(all, " ")
}
