package terminal

import (
	"context"
	"errors"
	"maps"
	"slices"
	"strconv"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/words"
)

// usualHours is how far back a history goes if nobody says, and steps is in how many.
const usualHours, steps = 24, 24

// history is how a reading went, or which values a setting had: `atmos history cpu.usage 1`.
func (a Atmosd) history(_ context.Context, given []string) (Printed, error) {
	if len(given) == 0 {
		return Printed{}, metric.Misasked(errors.New("say of what, such as `atmos history cpu.usage`"))
	}
	hours := float64(usualHours)
	if len(given) > 1 {
		v, err := strconv.ParseFloat(given[1], 64)
		if err != nil || !(v > 0) {
			return Printed{}, metric.Misasked(errors.New("the hours are a number, such as 24"))
		}
		hours = v
	}
	now := time.Now()
	from := now.Add(-time.Duration(hours * float64(time.Hour)))
	recorded, err := a.Store.History(given[0], from, now, steps)
	if err != nil {
		return Printed{}, err
	}
	m, err := a.named(given[0])
	if err != nil {
		return Printed{}, err
	}
	lines := a.recorded(m, recorded)
	if len(lines) == 0 {
		return said("Nothing was recorded in that time."), nil
	}
	return said(lines...), nil
}

// recorded has a line for each step or change, the oldest first: the item if there are several, when, and what it was.
func (a Atmosd) recorded(m metric.Metric, h metric.History) []string {
	shown := func(v any) string { return words.Value(m, v, a.Home) }
	var lines []string
	for _, key := range slices.SortedFunc(maps.Keys(h.Points), byNumber) {
		for _, step := range h.Points[key] {
			at, average, least, most := step[0], step[1], step[2], step[3]
			line := item(key) + words.Since(at) + "\t" + shown(average)
			if least != most {
				line += "\t" + shown(least) + " to " + shown(most)
			}
			lines = append(lines, line)
		}
	}
	for _, key := range slices.SortedFunc(maps.Keys(h.Changes), byNumber) {
		for _, change := range h.Changes[key] {
			lines = append(lines, item(key)+words.Since(float64(change.At))+"\t"+shown(change.Value))
		}
	}
	return lines
}
