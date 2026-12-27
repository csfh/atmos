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

// tellOf is a change with what to say of it, if anything.
func (s *session) tellOf(req protocol.Request, done metric.Done) told {
	var out view.Outcome
	switch req.Op {
	case "changes.undo", "changes.redo":
		out = pages.Turned(s.open.machine(), done, req.Op == "changes.undo")
	default:
		out = pages.Outcome(done)
	}
	if out == (view.Outcome{}) {
		return told{Done: done}
	}
	return told{done, &out}
}
