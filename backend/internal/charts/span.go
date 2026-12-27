package charts

import (
	"time"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Setting is which span is chosen.
const Setting = "atmos.chart_span"

// Span is how far back charts go.
type Span struct {
	// Name is what the setting has for it, and Label what it is called.
	Name, Label string
	// Ago is where a chart starts, and Half the time in the middle of it.
	Ago, Half string
	Length    time.Duration
	// Points is how many steps a chart of it has.
	Points int
}

var spans = []Span{
	{"hour", "Hour", "An hour ago", "30 minutes ago", time.Hour, 180},
	{"day", "Day", "24 hours ago", "12 hours ago", 24 * time.Hour, 288},
	{"month", "Month", "30 days ago", "15 days ago", 30 * 24 * time.Hour, 360},
}

// SpanNamed is that of the setting. It is a day unless something else is chosen.
func SpanNamed(name string) Span {
	for _, span := range spans {
		if span.Name == name {
			return span
		}
	}
	return spans[1]
}

// Every is how soon a chart of it has something new: about a step.
func (s Span) Every() time.Duration {
	return min(max(s.Length/time.Duration(s.Points), 10*time.Second), 2*time.Minute)
}

// Chosen is the menu of all spans.
func Chosen(m machine.Machine) view.Pick {
	name, _ := m.Text(Setting)
	out := view.Pick{Label: "Time range", Now: SpanNamed(name).Name, Does: view.Set(Setting, nil), Into: "value"}
	for _, span := range spans {
		out.Options = append(out.Options, metric.Option{Value: span.Name, Label: span.Label})
	}
	return out
}
