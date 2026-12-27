package search

import (
	"fmt"
	"math"
	"slices"
	"sort"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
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

// dropRepeatedMissing keeps one of the settings that this machine doesn't have for the same reason: both would say the
// same.
func dropRepeatedMissing(m machine.Machine, list []found) []found {
	type missing struct{ name, why string }
	told := map[missing]bool{}
	var out []found
	for _, f := range list {
		why := missingHere(m, f)
		if why == "" {
			out = append(out, f)
			continue
		}
		key := missing{f.name(), why}
		if !told[key] {
			told[key] = true
			out = append(out, f)
		}
	}
	return out
}

// missingHere is why this machine doesn't have a setting that a search found, or nothing. Pages and things are not missing.
func missingHere(m machine.Machine, f found) string {
	if !f.hasKey || f.isThing {
		return ""
	}
	it, ok := item(f.page, f.key)
	if !ok {
		return ""
	}
	switch it.Kind() {
	case view.Setting, view.Reading:
	default:
		return ""
	}
	if why := it.Why(m); why != "" {
		return words.Absent(why)
	}
	return ""
}

// putMissingLast puts settings that this machine doesn't have below those that fit as well. One that is called what is
// asked for stays above others that only have to do with it, or it would seem that there is nothing to know of it.
func putMissingLast(m machine.Machine, list []found, query string) []found {
	asked := strings.Fields(telling(query))
	called := func(f found) bool {
		return allWords(asked, func(w string) bool { return says(f.name(), w, math.MaxInt) })
	}
	isSetting := func(f found) bool { return f.hasKey && !f.isThing }
	var missing, there []found
	for _, f := range list {
		if isSetting(f) && missingHere(m, f) != "" {
			missing = append(missing, f)
		} else {
			there = append(there, f)
		}
	}
	belowPages := 0
	for belowPages < len(there) && !isSetting(there[belowPages]) {
		belowPages++
	}
	// From the last, so that those of one place keep their order.
	for _, one := range slices.Backward(missing) {

		at := belowPages
		for j, f := range slices.Backward(there) {

			if isSetting(f) && missingHere(m, f) == "" && (called(f) || !called(one)) {
				at = j + 1
				break
			}
		}
		there = slices.Insert(there, at, one)
	}
	return there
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

// result is a found thing as the window draws it: what it is called, what it is, and where it leads.
func result(m machine.Machine, f found, query string) view.Result {
	r := view.Result{Label: f.name(), Kind: f.kind(), Group: groupOf(f.kind()), Page: f.page, Section: f.section}
	r.At, r.Place, r.All = whereIs(f), leadsTo(m, f, query), f.isAll()
	switch {
	case f.isAll():
		// It is of none in particular.
	case f.isThing && f.thing.look == "app":
		r.Mark = view.App(f.thing.of)
	case f.isThing && f.thing.look == "theme":
		r.Mark = &view.Mark{Kind: "theme", Of: f.thing.of}
	default:
		r.Mark = view.OnPage(f.page)
	}
	if f.isThing && f.thing.look == "keys" {
		r.Keys = keysSaid(f)
	}
	r.Colors = themeColors(f)
	r.Why = whyFound(f, query)
	r.Missing = missingHere(m, f)
	r.Buttons = buttonsOf(m, f)
	return r
}

// whereIs is the page of a found thing and its section, as a page may be called the same as what is on it.
func whereIs(f found) string {
	page := pageLabel(f.page)
	switch {
	case f.section == "" || f.section == f.name() || f.section == page:
		return page
	case f.isService():
		return f.section // they are in a group that is called like the page
	}
	return page + " / " + f.section
}

// groupOf is the heading that results of a kind are listed under.
func groupOf(kind string) string {
	return map[string]string{
		"page": "Pages", "setting": "Settings", "thing": "On this machine", "shortcut": "Keyboard shortcuts", "service": "Services",
	}[kind]
}

// counted is how much was found.
func counted(count int) string {
	if count == 1 {
		return "1 result"
	}
	return fmt.Sprintf("%d results", count)
}

// keysSaid are the keys of a shortcut, as they are said beside its name.
func keysSaid(f found) string {
	keys := f.thing.of
	// By itself it could be anything: that of "Volume up" is called the same.
	if !strings.Contains(keys, " + ") && !strings.Contains(keys, " or ") {
		keys += " key"
	}
	if home, ok := inWindow(); ok && home.key == f.key {
		keys += " in Atmos"
	}
	return keys
}

// themeColors are the colors of a theme that a result is drawn in, as its card is. Nothing else has them.
func themeColors(f found) *view.Colors {
	if !f.isThing || f.thing.look != "theme" {
		return nil
	}
	colors := f.thing.colors
	return &colors
}

// whyFound is why a page or a setting was found when its name doesn't say so. Things are found by their names.
func whyFound(f found, query string) *view.Why {
	switch {
	case f.isThing:
		return nil
	case f.isPage():
		return toldBy(f.page, query)
	}
	return foundIn(f, query)
}

// buttonsOf is what can be done with a setting or a button now, as the window offers it.
func buttonsOf(m machine.Machine, f found) []view.Button {
	if !f.hasKey || f.isThing {
		return nil
	}
	it, ok := item(f.page, f.key)
	if !ok {
		return nil
	}
	return it.Buttons(m)
}
