package pages

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/rows"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// problems are what is wrong with this machine. What is ignored comes last, and quietly.
func problems(m machine.Machine) []view.Entry {
	var all []view.Entry
	for _, r := range m.Rows("diagnostics.problems") {
		all = append(all, problem(r))
	}
	slices.SortStableFunc(all, func(a, b view.Entry) int {
		switch {
		case a.Alert == b.Alert:
			return 0
		case a.Alert:
			return -1
		}
		return 1
	})
	return all
}

func problem(r metric.Row) view.Entry {
	name, ignored := r.Text("name"), r.Flag("ignored")
	// What can't be read on this page isn't counted, and is gone on the next.
	unread := r.Flag("unread")
	entry := view.Entry{
		Key: name, Title: r.Text("title"), Mark: view.OnPage("diagnostics"), Detail: wrong(r),
		Alert: !unread && !ignored, Leads: leads(r), Asides: asides(r),
	}
	if entry.Leads != nil {
		entry.Mark = view.OnPage(entry.Leads.Page)
	}
	if unread {
		entry.Title = NameOf(name).String()
		return entry
	}
	if onDisk(r) {
		entry.Title = "Disks: " + entry.Title
	}
	label := "Ignore"
	if ignored {
		label = "Stop ignoring"
	}
	ignore := view.Run("diagnostics.ignore", view.Args{"name": name, "on": !ignored}, name)
	entry.Buttons = append(entry.Buttons, view.Button{Label: label, Does: &ignore})
	// In the user's own files. Once one is saved, Hyprland reads it again.
	if file := r.Text("file"); file != "" {
		edit := view.Run("diagnostics.edit", view.Args{"file": file}, file)
		entry.Buttons = append(entry.Buttons, view.Button{Label: "Edit", Does: &edit})
	}
	return entry
}

func onDisk(r metric.Row) bool {
	table := r.Text("table")
	return table == "disks.mounted" || table == "disks.drives"
}

// wrong is what is wrong with a thing, and what to do about it.
func wrong(r metric.Row) view.Detail {
	reason := r.Text("reason")
	if r.Flag("unread") {
		return view.Details(words.Sentence("Couldn't be read: " + reason))
	}
	if advice := r.Text("advice"); advice != "" {
		reason += ". " + advice
	}
	left := ""
	if free, ok := r["free"].(float64); ok { // of a large disk a few percent are a lot
		left = words.Storage(free) + " free"
	}
	return view.Details(words.Capital(reason), left)
}

// leads is where the thing is that a problem is about: the very row, as others of the list may be fine.
func leads(r metric.Row) *view.Place {
	table := r.Text("table")
	if table == "" && r.Flag("unread") {
		table = r.Text("name")
	}
	place, _, ok := home(table)
	switch {
	case !ok:
		return nil
	case r.Flag("unread"):
	case onDisk(r):
		place.Entry = r.Text("row")
	default:
		place.Entry, place.Find = r.Text("row"), r.Text("title")
	}
	return &place
}

// asides are what the page of a thing has for it, without going there.
func asides(r metric.Row) []view.Button {
	switch table, row := r.Text("table"), r.Text("row"); {
	case table == "services.system", table == "services.user":
		return rows.Mends(table == "services.user", row, r.Text("title"), r.Text("starting"))
	case table == "disks.mounted" && r.Flag("explorable"):
		return []view.Button{rows.ShowUsage(row)}
	}
	return nil
}
