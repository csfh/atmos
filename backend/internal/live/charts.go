package live

import (
	"context"
	"time"

	"github.com/csfh/atmos/backend/internal/charts"
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// history sends the charts of a page, all together: one by one, some would still be about another time.
type history struct {
	store *metric.Store
	names []string
	send  func([]view.Plot)
	// turned has the span in it when another was chosen.
	turned chan charts.Span
	span   charts.Span
}

// of has them go as far back as the setting says.
func (h *history) of(m machine.Machine) {
	name, known := m.Text(charts.Setting)
	if span := charts.SpanNamed(name); known && span != h.span {
		h.span = span
		// One that was chosen before and isn't drawn yet doesn't matter any more.
		select {
		case <-h.turned:
		default:
		}
		h.turned <- span
	}
}

// run sends them whenever another span is chosen, and again as soon as there is something new in them.
func (h *history) run(ctx context.Context, now func() machine.Machine) {
	var span charts.Span
	var again <-chan time.Time
	for {
		select {
		case <-ctx.Done():
			return
		case span = <-h.turned:
		case <-again:
		}
		h.send(h.drawn(now(), span))
		again = time.After(span.Every())
	}
}

func (h *history) drawn(m machine.Machine, span charts.Span) []view.Plot {
	to := time.Now()
	all := make([]view.Plot, len(h.names))
	for i, name := range h.names {
		had, err := h.store.History(name, to.Add(-span.Length), to, span.Points)
		all[i] = charts.Of(m, name, span, had, err)
	}
	return all
}
