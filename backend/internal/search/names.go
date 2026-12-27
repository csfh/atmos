package search

import (
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Named are settings, readings and actions, for those who know them by their names.
type Named struct {
	Metrics []metric.Metric
	Actions []metric.Action
}

// Names are those of these metrics, and those of the actions, whose names begin with what is asked for, or else what a
// search finds for it: for "night light" that is displays.night_light.
func Names(metrics []metric.Metric, asked string) Named {
	begins := pick(metrics, func(name, _ string) bool { return strings.HasPrefix(name, asked) })
	if len(begins.Metrics)+len(begins.Actions) > 0 {
		return begins
	}
	var about []string
	for _, f := range finding(asked) {
		if f.hasKey {
			about = append(about, f.about())
		}
	}
	// What is in a table is changed by actions.
	return pick(metrics, func(name, table string) bool {
		return slices.Contains(about, name) || table != "" && slices.Contains(about, table)
	})
}

// pick are those whose name fits, and for an action the name of the table that it is for.
func pick(metrics []metric.Metric, fits func(name, table string) bool) (all Named) {
	for _, m := range metrics {
		if fits(m.Name, "") {
			all.Metrics = append(all.Metrics, m)
		}
	}
	for _, a := range metric.Actions() {
		if fits(a.Name, a.Table) {
			all.Actions = append(all.Actions, a)
		}
	}
	return all
}

// about is the name of the metric or the action that a found item is about. The key of a list or a chart says first
// that it is one, and that of a row within a list says last which.
func (f found) about() string {
	if it, ok := item(f.page, f.key); ok {
		if metric, _, _, chosen := it.Chooses(); chosen {
			return metric
		}
	}
	key := strings.TrimPrefix(strings.TrimPrefix(f.key, "list "), "chart ")
	name, _, _ := strings.Cut(key, " ")
	return name
}
