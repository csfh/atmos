package search

import (
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/entering"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// InList is what the search of a list of a page finds, in the list itself and in those that go along with it.
func InList(page view.Page, list, query string) view.Sought {
	out := view.Sought{List: list, Query: query, Rows: map[string][]string{}}
	var all []view.Entry
	var of []string // the list of each row
	for _, section := range page.Sections {
		for _, item := range section.Items {
			if item.List == nil || item.Key != list && item.List.Along != list {
				continue
			}
			all = append(all, item.Rows...)
			of = append(of, slices.Repeat([]string{item.Key}, len(item.Rows))...)
			out.Rows[item.Key] = []string{}
		}
	}
	found := sought(all, strings.ToLower(strings.TrimSpace(query)))
	for _, at := range found {
		out.Rows[of[at]] = append(out.Rows[of[at]], all[at].Key)
	}
	out.Count, out.Of, out.Says = len(found), len(all), counted(len(found))
	if len(found) == 0 {
		out.Says = "Nothing matches “" + strings.TrimSpace(query) + "”"
		// Who looks for keys mostly wants to know whether they are free.
		if keys, ok := entering.Combination(query); ok && list == "list keys.shortcuts" {
			out.Says = unused(keys)
		}
	}
	return out
}

// MenuOn are the options of a menu on a page: that of an item, or the one with this label that a row of a list has. The
// label may be empty where a row has only one. Ok is false when there is no such menu.
func MenuOn(page view.Page, key, entry, label string) ([]metric.Option, bool) {
	for _, section := range page.Sections {
		for _, item := range section.Items {
			if item.Key != key {
				continue
			}
			if entry == "" {
				return optionsOf(item.Pick)
			}
			at := slices.IndexFunc(item.Rows, func(row view.Entry) bool { return row.Key == entry })
			if at < 0 {
				return nil, false
			}
			picks := item.Rows[at].Picks
			for i := range picks {
				if picks[i].Label == label || label == "" && len(picks) == 1 {
					return optionsOf(&picks[i])
				}
			}
		}
	}
	return nil, false
}

func optionsOf(pick *view.Pick) ([]metric.Option, bool) {
	if pick == nil {
		return nil, false
	}
	return pick.Options, true
}
