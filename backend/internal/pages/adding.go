package pages

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// adding are the actions that add something to a list, and which.
var adding = map[string]string{
	"apps.add_terminal":          "apps.installed",
	"apps.add_web":               "apps.installed",
	"environment.set":            "environment.variables",
	"hooks.add":                  "hooks.scripts",
	"input.add_compose":          "input.compose",
	"keys.add_shortcut":          "keys.shortcuts",
	"notifications.add_reminder": "notifications.reminders",
	"profiles.save":              "profiles.saved",
	"profiles.update":            "profiles.saved",
}

// Listed are the keys of the rows of the list that an action adds to, if this page has it.
func Listed(page view.Page, action string) []string {
	var keys []string
	for _, e := range listOf(page, adding[action]).Rows {
		keys = append(keys, e.Key)
	}
	return keys
}

// Added says where the row is that an action has added to a list, which had these before. One that was replaced is there
// again, by the name that the action was given.
func Added(page view.Page, action string, args metric.Args, had []string, out *view.Outcome) {
	list := listOf(page, adding[action])
	at := slices.IndexFunc(list.Rows, func(e view.Entry) bool { return !slices.Contains(had, e.Key) })
	isNew := at >= 0
	if !isNew {
		at = slices.IndexFunc(list.Rows, func(e view.Entry) bool { return e.Key == args.Text("name") })
	}
	if at < 0 {
		return
	}
	row := list.Rows[at]
	out.Added = &view.Place{Page: page.Slug, Key: list.Key, Entry: row.Key}
	if isNew {
		out.Heard = row.Title + " was added to the list"
	}
}

// listOf is the list of a page that shows a table, or an empty one.
func listOf(page view.Page, table string) view.Item {
	for _, section := range page.Sections {
		for _, item := range section.Items {
			if table != "" && item.Kind == view.List && item.Key == listKey(table) {
				return item
			}
		}
	}
	return view.Item{}
}
