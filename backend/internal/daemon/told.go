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
	var out view.Outcome
	switch req.Op {
	case "changes.undo", "changes.redo":
		out = pages.Turned(s.open.machine(), done, req.Op == "changes.undo")
	case "actions.run":
		args, _ := req.Value.(map[string]any)
		out = pages.Ran(s.open.machine(), req.Key, args, done)
		pages.Added(s.open.shown(), req.Key, args, had, &out)
	default:
		out = pages.Outcome(done)
	}
	if out == (view.Outcome{}) {
		return told{Done: done}
	}
	return told{done, &out}
}
