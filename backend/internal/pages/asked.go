package pages

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Asked is a change that a client has asked for: the operation, what it is about, and what it was given. Had are the rows
// of the list that it may have added something to, as they were before.
type Asked struct {
	Op, Key string
	Value   any
	Had     []string
}

// Said is what to say to who has this page open of what came of a change, or nil when there is nothing.
func Said(m machine.Machine, shown view.Page, asked Asked, done metric.Done) *view.Outcome {
	var out view.Outcome
	switch asked.Op {
	case "changes.undo", "changes.redo":
		out = Turned(m, done, asked.Op == "changes.undo")
	case "actions.run":
		args, _ := asked.Value.(map[string]any)
		out = Ran(m, asked.Key, args, done)
		Added(shown, asked.Key, args, asked.Had, &out)
	default:
		out = Outcome(done)
	}
	if out == (view.Outcome{}) {
		return nil
	}
	return &out
}
