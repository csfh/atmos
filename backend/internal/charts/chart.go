package charts

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Of is the chart of a metric over a span, from what was recorded or why that couldn't be read.
func Of(m machine.Machine, name string, span Span, had metric.History, failed error) view.Plot {
	out := view.Plot{Metric: name, From: had.From, To: had.To, Step: had.StepMs, Ago: span.Ago, Half: span.Half}
	if failed != nil {
		out.Blank = words.Absent(metric.Why(failed))
		return out
	}
	of, _ := metric.Named(name)
	now := m.Reading(name).Values
	lines, which := drawn(name, had.Points, func(line string) bool { return now[line] != nil })
	if len(lines) == 0 {
		out.Blank = "Nothing recorded yet"
		return out
	}
	out.Which, out.Top = which, scale(of.Unit, lines)
	out.Ticks = []string{tick(of.Unit, out.Top), tick(of.Unit, out.Top/2)}
	for _, l := range lines {
		out.Lines = append(out.Lines, l.shown(of, len(lines) == 1))
	}
	return out
}

// shown is a line with all of its points in words. A lone one also tells the highest.
func (l line) shown(of metric.Metric, lone bool) view.Line {
	out := view.Line{Name: l.name, Points: make([]view.Sample, len(l.points))}
	for i, p := range l.points {
		at := view.Sample{At: int64(p[0]), Average: p[1], Highest: p[3], Says: words.Number(of.Unit, p[1])}
		if lone {
			at.Peak = words.Number(of.Unit, p[3])
		}
		out.Points[i] = at
	}
	return out
}
