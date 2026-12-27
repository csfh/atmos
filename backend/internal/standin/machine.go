package standin

import (
	"maps"
	"slices"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/protocol"
)

// recorded is how a metric went, or why that can't be read.
type recorded struct {
	metric.History
	Error string `json:"error"`
}

// past is that of each metric that a test has given one.
type past map[string]recorded

// put has a metric read like this from now on.
func (s *Standin) put(req protocol.Request) error {
	if err := known(req.Key); err != nil {
		return err
	}
	var r metric.Reading
	if err := read(req.Value, &r); err != nil {
		return err
	}
	for _, row := range r.Rows {
		maps.DeleteFunc(row, func(_ string, value any) bool { return value == nil }) // atmosd leaves out what there isn't
	}
	s.on = machinetest.With(s.on, req.Key, r)
	return nil
}

// get answers with how a metric is read now.
func (s *Standin) get(req protocol.Request) error {
	if err := known(req.Key); err != nil {
		return err
	}
	return s.answer(req, s.on.Reading(req.Key))
}

func (s *Standin) putHistory(req protocol.Request) error {
	var had recorded
	if err := read(req.Value, &had); err != nil {
		return err
	}
	s.past[req.Key] = had
	return known(req.Key)
}

// metrics answers with the metrics of the page that is the key, or with all that there are.
func (s *Standin) metrics(req protocol.Request) error {
	page, ok := pages.Named(req.Key)
	var all []metric.Metric
	for _, m := range metric.All() {
		if !ok || slices.Contains(page.Metrics(), m.Name) {
			all = append(all, m)
		}
	}
	return s.answer(req, metric.Catalogue(all, nil)["metrics"])
}
