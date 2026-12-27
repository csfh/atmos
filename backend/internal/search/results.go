package search

import (
	"fmt"
	"slices"
	"sort"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
)

// Find is what a search finds for a query, in the order to show it: the pages and settings that the query is about, and
// the things of this machine that have its name. It is every page and setting, and every thing, that a client needs to
// draw a result without knowing anything of its own. Needs says what to read before it is asked.
func Find(m machine.Machine, query string) view.Found {
	out := view.Found{Query: query, Results: []view.Result{}}
	if strings.TrimSpace(query) == "" {
		return out
	}
	settings, count := 0, 0
	for _, f := range results(m, query) {
		out.Results = append(out.Results, result(m, f, query))
		if f.kind() == "setting" {
			settings++
		}
		if !f.isAll() {
			count++
		}
	}
	if !onlyKeys(query) {
		out.Asked = telling(query)
	}
	switch {
	case len(out.Results) == 0:
		out.None, out.Free = nothingFound(m, query)
		out.Says = out.None
		if !out.Free {
			out.Instead = inPackages(query)
		}
		// What there is on this machine is mostly there in a moment.
		out.Reading = slices.ContainsFunc(Metrics, func(name string) bool { return m.State(name) == metric.Pending })
	case settings == most:
		out.Says = fmt.Sprintf("The %d best matches", count)
		out.More = fmt.Sprintf("These are the %d best matches. Type more to narrow them down.", most)
	default:
		out.Says = counted(count)
	}
	return out
}

// Needs are the metrics that Find reads: those of its things, and those that every page is made from, as its settings
// are found on them.
func Needs() []string {
	seen := map[string]bool{}
	var out []string
	add := func(metrics []string) {
		for _, metric := range metrics {
			if !seen[metric] {
				seen[metric] = true
				out = append(out, metric)
			}
		}
	}
	add(Metrics)
	for _, p := range pages.All {
		add(p.Metrics())
	}
	slices.Sort(out)
	return out
}

// results is what is found, in order: the things that have the name asked for, and the pages and settings that are
// about it, put together so that the one that is meant comes first.
func results(m machine.Machine, query string) []found {
	mine := things(m, query)
	// Keys are only keys: nothing else has them, so nothing else is listed.
	if onlyKeys(query) {
		return mine
	}
	toDo := len(mine) == 0
	if toDo {
		mine = thingsToDo(m, query)
	}
	list := pagesAndSettings(query, mine, toDo)
	list = leadToPages(m, list)
	list = dropRepeatedMissing(m, list)
	list = putMissingLast(m, list, query)
	// Pages come first, or settings do when the first is a setting.
	if len(list) > 0 {
		first := list[0].hasKey
		sort.SliceStable(list, func(i, j int) bool { return list[i].hasKey == first && list[j].hasKey != first })
	}
	return combine(m, query, mine, list, toDo)
}

// pagesAndSettings is what the query is about among the pages and settings: what has every word of it, or else the
// guess at what was meant. A guess is the one thing that is also called what is asked for, with nothing else that is.
func pagesAndSettings(query string, mine []found, toDo bool) []found {
	switch {
	case len(mine) == 0:
		return lookFor(query)
	case toDo:
		return finding(query)
	}
	return fitting(query)
}

// leadToPages is a page instead of a button that this machine has no use for: the button isn't there to be led to, but
// its page is.
func leadToPages(m machine.Machine, list []found) []found {
	for i, f := range list {
		if !f.hasKey || !pages.Needless(m, f.key) {
			continue
		}
		page := pageFound(f.page, pageLabel(f.page))
		list = slices.Delete(list, i, i+1)
		if !slices.Contains(list, page) {
			list = slices.Insert(list, i, page)
		}
		break
	}
	return list
}

// combine puts the things first where the query is sure to be about them, and the pages and settings after them. The
// things of a query that is about a thing come first too, unless an app is meant before the pages.
func combine(m machine.Machine, query string, mine, list []found, toDo bool) []found {
	named := toDo && len(mine) > 0 && isNamed(mine[0], query)
	asked := query
	if toDo {
		asked = withoutAsides(query)
	}
	if named || len(mine) > 0 && !anyCalled(list, asked) {
		return joinFound(mine, list)
	}
	if !toDo && slices.ContainsFunc(mine, func(t found) bool { return isAppBefore(t, list, query) }) {
		var first, last []found
		for _, t := range mine {
			if !t.isShortcut() && !t.isService() {
				first = append(first, t)
			} else {
				last = append(last, t)
			}
		}
		// An app that is meant comes before the others that are the same kind.
		sort.SliceStable(first, func(i, j int) bool {
			return isAppBefore(first[i], list, query) && !isAppBefore(first[j], list, query)
		})
		return joinFound(first, list, last)
	}
	guess := len(mine) == 0 && len(fitting(query)) == 0
	if guess {
		return joinFound(list, thingsLike(m, query))
	}
	return joinFound(list, mine)
}

// joinFound is these lists one after another, in a new list.
func joinFound(lists ...[]found) []found {
	var out []found
	for _, list := range lists {
		out = append(out, list...)
	}
	return out
}
