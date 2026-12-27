package daemon

import (
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/protocol"
	"github.com/csfh/atmos/backend/internal/view"
)

// told is how a change went, with what to say of it.
type told struct {
	metric.Done
	Outcome *view.Outcome `json:"outcome,omitempty"`
}

// tellOf is a change with what to say of it, if anything. The list that it may have added something to had these rows.
func (s *session) tellOf(req protocol.Request, done metric.Done, had []string) told {
	asked := pages.Asked{Op: req.Op, Key: req.Key, Value: req.Value, Had: had}
	return told{done, pages.Said(s.open.machine(), s.open.shown(), asked, done)}
}
