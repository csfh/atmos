package pages

import (
	"time"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/rows"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// changesMade are those that were made, the latest first. The engine says what can be undone or made again.
func changesMade(m machine.Machine) []view.Entry {
	var all []view.Entry
	last := ""
	for _, r := range m.Rows("atmos.changes") {
		told, id := Tell(m, r), r.Text("id")
		detail, went := told.Went()
		if r.Flag("undone") {
			detail = detail.And("undone")
		}
		entry := view.Entry{
			Key: id, Title: told.Title(), Detail: detail, Went: went, Mark: view.OnPage(told.Page),
			Value: words.Since(r.Number("at")), Exact: r.Text("when"),
		}
		if place, ok := changedAt(r.Text("name")); ok {
			entry.Leads = &place
		}
		if r.Flag("undo") {
			entry.Buttons = append(entry.Buttons, turn("Undo", "changes.undo", id))
		}
		if r.Flag("redo") {
			entry.Buttons = append(entry.Buttons, turn("Redo", "changes.redo", id))
		}
		if title := past(r.Number("at")); title != last {
			entry.Heading, last = &view.Entry{Key: "heading " + title, Title: title}, title
		}
		all = append(all, entry)
	}
	rows.Lone(all)
	return all
}

// turn is a button that undoes a change, or makes it again.
func turn(label, op, id string) view.Button {
	return view.Button{Label: label, Does: &view.Call{Op: op, Name: id, Key: op + " " + id}}
}

// past is the title of the group that a change is in by its age, of which its row tells days from the first whole one
// on.
func past(at float64) string {
	switch days := time.Since(time.UnixMilli(int64(at))).Hours() / 24; {
	case days < 1:
		return "Last 24 hours"
	case days < 7:
		return "Last 7 days"
	case days < 30:
		return "Last 30 days"
	}
	return "Older changes"
}

// resetPlan is what a reset would do: a setting goes back to what it was, and a file goes, or loses what Atmos wrote
// into it.
func resetPlan(m machine.Machine) []view.Entry {
	var all []view.Entry
	for _, r := range m.Rows("atmos.reset_plan") {
		password := ""
		if r.Flag("password") {
			password = "asks for your password"
		}
		if file := r.Text("file"); file != "" {
			all = append(all, view.Entry{
				Key: r.Text("id"), Title: file, Mark: view.OnPage("changes"),
				Detail: view.Details(words.Raised(r.Text("does")), password),
			})
			continue
		}
		told := Tell(m, Back(r))
		detail, went := told.Went()
		entry := view.Entry{Key: r.Text("id"), Title: told.Title(), Mark: view.OnPage(told.Page), Went: went}
		if why := r.Text("why_not"); why != "" {
			entry.Detail, entry.Alert = detail.And(why), true
		} else {
			entry.Detail = detail.And(password)
		}
		all = append(all, entry)
	}
	return all
}

// Back is a change the other way round: a reset goes from what is now to what was.
func Back(r metric.Row) metric.Row {
	out := r
	for _, end := range []string{"", "_called"} {
		out = out.With("was"+end, r["now"+end]).With("now"+end, r["was"+end])
	}
	return out
}
