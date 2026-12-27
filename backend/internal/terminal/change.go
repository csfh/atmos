package terminal

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/words"
)

// done is what came of a change.
func (a Atmosd) done(done metric.Done) Printed {
	var out Printed
	if done.Said != "" {
		out.Lines = append(out.Lines, done.Said)
	}
	for _, missed := range done.Missed {
		out.Lines = append(out.Lines, "Couldn't change "+strings.Join(missed.Names, ", ")+": "+missed.Reason+".")
	}
	if len(done.Would) > 0 {
		out.Lines = append(out.Lines, "This would change "+strings.Join(done.Would, ", ")+".")
	}
	switch {
	case done.Change != nil:
		out.Lines = append(out.Lines, a.change(done.Change))
		if done.Change["until"] != nil {
			keep := "This is undone in a few seconds. To keep it: atmos keep " + done.Change.Text("id")
			out.Lines = append(out.Lines, keep)
		}
	case len(out.Lines) == 0:
		out.Lines = []string{"Done."}
	}
	return out
}

// change is a row of atmos.changes in a line, such as "idle.lock: 10 min → 15 min, undone".
func (a Atmosd) change(r metric.Row) string {
	if r.Flag("undone") {
		return a.told(r) + ", undone"
	}
	return a.told(r)
}

// told is what changed in the words of the pages, but after the name that it is typed by.
func (a Atmosd) told(r metric.Row) string {
	told := pages.Tell(a.machine(), r)
	line := strings.TrimSpace(r.Text("name") + " " + told.Of)
	if what := r.Text("what"); what != "" {
		line += " (" + words.Within(what) + ")"
	}
	told.Of = ""
	if went, _ := told.Went(); len(went) > 0 {
		line += ": " + went.String()
	}
	return line
}
