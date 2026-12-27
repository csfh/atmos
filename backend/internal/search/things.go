package search

import (
	"slices"
	"sort"
	"strconv"
	"strings"
	"unicode/utf8"

	"github.com/csfh/atmos/backend/internal/entering"
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
)

// Metrics are the tables whose rows are found by name, on whatever page they are: what the things of this machine are
// made from. Those of equal fit are listed in this order. A caller reads them before it searches.
var Metrics = []string{
	"apps.installed",
	"agents.installed",
	"appearance.themes",
	"bluetooth.devices",
	"network.wifi_networks",
	"network.vpns",
	"input.devices",
	"disks.mounted",
	"disks.drives",
	"profiles.saved",
	"audio.programs",
	"services.user",
	"services.system",
	"keys.shortcuts",
}

// How many of each kind of thing a search lists. The first are the apps and devices, then the shortcuts after them,
// which are many and nearly the same, such as one for each workspace. Services come last: there are hundreds, and few
// are ever looked for.
const (
	mostThings    = 8
	mostShortcuts = 4
	mostServices  = 4
)

// named is a thing of this machine, and the words of its name.
type named struct {
	found found
	// own is its name in words, and all is the same with each two in a row as one.
	own []string
	all []string
}

// names are all the things of this machine that have a name, from the rows of their tables as they are now.
func names(m machine.Machine) []named {
	var out []named
	for _, table := range append(slices.Clone(Metrics), "") {
		home, ok := homeOf(table)
		if table == "" {
			home, ok = inWindow()
		}
		if !ok {
			continue
		}
		for _, t := range namedThings(m, table, home) {
			f := home
			f.isThing, f.thing = true, t
			out = append(out, named{found: f, own: plain(t.name), all: tokens(t.name)})
		}
	}
	return out
}

// inWindow is where the shortcuts are that work in the window, which no table has.
func inWindow() (found, bool) {
	return findItem([]string{"keybindings"}, func(it pages.Item) bool {
		return it.Kind() == view.List && len(it.Metrics()) == 0
	})
}

// namedThings are what a table has names for, as things. Its home is the page and list that has its rows.
func namedThings(m machine.Machine, table string, home found) []thing {
	if table == "appearance.themes" {
		var out []thing
		for _, row := range m.Rows(table) {
			slug := row.Text("slug")
			colors := view.Colors{
				Dark: row.Flag("dark"), Accent: row.Text("accent"),
				Background: row.Text("background"), Foreground: row.Text("foreground"),
			}
			out = append(out, thing{row: "theme-" + slug, name: row.Text("name"), look: "theme", of: slug, colors: colors})
		}
		return out
	}
	it, ok := item(home.page, home.key)
	if !ok || it.Kind() != view.List {
		return nil
	}
	var out []thing
	for _, entry := range it.Entries(m) {
		out = append(out, thingOf(home, entry))
	}
	return out
}

// thingOf is a row of a list as a thing: by its app's icon when it has one, by its keys on the shortcuts page, and
// otherwise by the page.
func thingOf(home found, entry view.Entry) thing {
	t := thing{row: entry.Key, name: entry.Title, look: "page"}
	switch {
	case entry.Mark != nil && entry.Mark.Kind == "app" && entry.Mark.Of != "":
		t.look, t.of = "app", entry.Mark.Of
	case entry.Mark == nil && home.page == "keybindings":
		t.look, t.of = "keys", strings.Join(entry.Keys, " or ")
	}
	return t
}

// sumsUp are the pages that show what others have, and so come after those that have a thing on their own.
var sumsUp = []string{"monitor", "diagnostics", "sentinel", "home", "favorites"}

// homeOf is where a table is at home: not on a page that sums up others, unless it is only there. Where it has a row of
// its own comes before a drawing that is made of it, such as the preview of the desktop.
func homeOf(metric string) (found, bool) {
	order := make([]string, 0, len(pages.All))
	for _, p := range pages.All {
		if !slices.Contains(sumsUp, p.Slug) {
			order = append(order, p.Slug)
		}
	}
	order = append(order, sumsUp...)
	// What is drawn is at home where it chooses the metric, and a list where it has the metric as its table.
	isOwn := func(it pages.Item) bool {
		switch it.Kind() {
		case view.Drawing:
			chosen, _, _, ok := it.Chooses()
			return ok && chosen == metric
		case view.List:
			return it.Metrics()[0] == metric
		}
		return true
	}
	if f, ok := findHome(order, metric, isOwn); ok {
		return f, true
	}
	return findHome(order, metric, func(pages.Item) bool { return true })
}

// findHome is the first item of the pages in this order that shows the metric, and that the test takes.
func findHome(order []string, metric string, test func(pages.Item) bool) (found, bool) {
	return findItem(order, func(it pages.Item) bool { return slices.Contains(it.Metrics(), metric) && test(it) })
}

// findItem is the first item of the pages in this order that the test takes.
func findItem(order []string, test func(pages.Item) bool) (found, bool) {
	for _, slug := range order {
		for _, p := range pages.All {
			if p.Slug != slug {
				continue
			}
			for _, section := range p.Sections {
				for _, it := range section.Items {
					if test(it) {
						return found{page: slug, key: placeKey(it), hasKey: true, label: p.Label, section: section.Title}, true
					}
				}
			}
		}
	}
	return found{}, false
}

// doing are the words of what people want to do with something that has a name: "uninstall firefox", "switch to tokyo
// night".
var doing = []string{
	"a", "an", "app", "apply", "change", "close", "connect", "delete", "disconnect", "edit", "eject", "end", "for",
	"forget", "from", "kill", "launch", "my", "of", "open", "pair", "quit", "remove", "restart", "run", "s", "set",
	"start", "stop", "switch", "the", "to", "uninstall", "unpair", "use",
}

// kindOf is what the things of a page are called, besides what the page is.
func kindOf(page string) string {
	switch page {
	case "applications":
		return "app program"
	case "agentic":
		return "agent"
	case "appearance":
		return "theme"
	case "bluetooth", "input":
		return "device"
	case "network":
		return "wi-fi vpn"
	case "disks":
		return "drive"
	case "sound":
		return "volume audio mute unmute"
	case "keybindings":
		return "shortcut"
	}
	return ""
}

// onlyThings are what is only done with a thing, and not with a setting.
var onlyThings = []string{"disconnect", "eject", "forget", "kill", "quit", "uninstall", "unpair"}

// things finds what has a name of its own on this machine, such as a device or an app: every word of the query begins a
// word of the name, or is within one. A single letter finds none.
func things(m machine.Machine, query string) []found {
	// A shortcut is found by its keys, too, and when the query is only keys nothing else is.
	if chord, ok := entering.ChordOf(query); ok {
		found := ranked(m, query, keyRank(chord))
		if len(found) > 0 || onlyKeys(query) {
			return found
		}
	}
	asked := plain(query)
	return ranked(m, query, func(n named) (int, bool) {
		all := func(test func(string, string) bool) bool {
			return allWords(asked, func(a string) bool {
				return anyWord(n.all, func(word string) bool { return test(a, word) })
			})
		}
		first := len(n.all) > 0 && strings.HasPrefix(n.all[0], asked[0])
		switch {
		case all(startsWith):
			return toInt(!first), true
		case all(within):
			return 2, true
		}
		return 0, false
	})
}

// thingsToDo finds what is called by a query that also says what to do with it or what kind of thing it is, as in
// "remove night profile". All other words must be of its name, and whole but for the last, which may still be typed:
// those of services and shortcuts are common ones, and those of what plays are of apps, so these must be meant as well.
func thingsToDo(m machine.Machine, query string) []found {
	asked := plain(query)
	var about []string
	for _, word := range asked {
		if !slices.Contains(doing, word) {
			about = append(about, word)
		}
	}
	runs := anyWord(asked, func(w string) bool { return w == "start" || w == "stop" || w == "restart" })
	var last string
	if len(asked) > 0 {
		last = asked[len(asked)-1]
	}
	return ranked(m, query, func(n named) (int, bool) { return doingFit(n, about, last, runs) })
}

// doingFit is how well a thing fits what is to be done with it, from the number of words that are not its name, and
// whether it fits at all. The words that are not its name must be what kind of thing it is.
func doingFit(n named, about []string, last string, runs bool) (int, bool) {
	called, others := splitCalled(n, about, last)
	home := tokens(n.found.label + " " + kindOf(n.found.page))
	kind := func(word string) bool {
		return utf8.RuneCountInString(word) > 2 && anyWord(home, func(of string) bool { return strings.HasPrefix(of, word) })
	}
	plays := n.found.page == "sound"
	common := plays || n.found.isShortcut() || n.found.isService() && !runs
	fits := anyWord(called, func(w string) bool { return utf8.RuneCountInString(w) > 2 }) && allWords(others, kind)
	// Of "tokyo night" and "night", the first is what is called so.
	return len(others), fits && !(common && len(others) == 0)
}

// splitCalled is the words about a thing that are of its name, and those that are not. The last word is called when
// it begins one of its words, as it may still be typed.
func splitCalled(n named, about []string, last string) (called, others []string) {
	for _, word := range about {
		calls := anyWord(n.all, func(of string) bool {
			return of == word || word == last && strings.HasPrefix(of, word)
		})
		if calls {
			called = append(called, word)
		} else {
			others = append(others, word)
		}
	}
	return called, others
}

// isNamed is whether a query is sure to be about this thing. It has its whole name, and either that is of several
// words, for "tokyo night theme" is about that theme though there is a night light, too, or it is something to do with
// such things.
func isNamed(f found, query string) bool {
	asked := plain(query)
	var name []string
	if f.isThing {
		name = plain(f.thing.name)
	}
	sure := len(name) > 1 || anyWord(asked, func(w string) bool { return slices.Contains(onlyThings, w) })
	return sure && len(name) > 0 && allWords(name, func(w string) bool { return slices.Contains(asked, w) })
}

// isAppBefore is whether an app is meant before all of these pages and settings: it has the words of the query in its
// name, and they have them only among what they are also called.
func isAppBefore(app found, others []found, query string) bool {
	asked := plain(query)
	var name []string
	if app.isThing {
		name = plain(app.thing.name)
	}
	says := func(f found) bool {
		own := plain(f.name())
		return anyWord(asked, func(a string) bool {
			return anyWord(own, func(word string) bool { return strings.HasPrefix(word, a) })
		})
	}
	isApp := app.page == "applications" && !app.isAll()
	return isApp && len(asked) > 0 && allWords(asked, func(w string) bool { return slices.Contains(name, w) }) &&
		!slices.ContainsFunc(others, says)
}

// thingsLike finds what has nearly that name, for a query that finds nothing: with a typo in it, or with more words than
// the name has, as in "firefox browser".
func thingsLike(m machine.Machine, query string) []found {
	asked := plain(query)
	telling := func(word string) bool { return utf8.RuneCountInString(word) >= 3 && !isAside(word) }
	found := ranked(m, query, func(n named) (int, bool) {
		fits := func(a string) bool {
			return anyWord(n.all, func(word string) bool { return strings.HasPrefix(word, a) || mistyped(a, word) })
		}
		switch {
		case allWords(asked, fits):
			return 0, true
		case allWords(n.own, func(w string) bool { return slices.Contains(asked, w) }) && anyWord(n.own, telling):
			return 1, true
		}
		return 0, false
	})
	if len(found) > 0 {
		return found
	}
	return ranked(m, query, func(n named) (int, bool) { return 0, closeTo(n.own, asked) })
}

// ranked is the things that a rank takes, best first, in each group that is listed on its own.
func ranked(m machine.Machine, query string, rank func(named) (int, bool)) []found {
	if utf8.RuneCountInString(strings.TrimSpace(query)) < 2 || len(plain(query)) == 0 {
		return nil
	}
	type scored struct {
		found found
		rank  int
	}
	var all []scored
	for _, n := range names(m) {
		if r, ok := rank(n); ok {
			all = append(all, scored{n.found, r})
		}
	}
	sort.SliceStable(all, func(i, j int) bool { return all[i].rank < all[j].rank })
	var keys, others []found
	for _, s := range all {
		if s.found.isShortcut() {
			keys = append(keys, s.found)
		} else {
			others = append(others, s.found)
		}
	}
	var services, things []found
	for _, f := range others {
		if f.isService() {
			services = append(services, f)
		} else {
			things = append(things, f)
		}
	}
	var out []found
	out = append(out, shortened(m, query, things, mostThings)...)
	out = append(out, shortened(m, query, keys, mostShortcuts)...)
	out = append(out, shortened(m, query, services, mostServices)...)
	return out
}

// shortened is the best of what was found, and after them a way to the rest in each list that has more. It takes the
// room of one, so where only one is left that is there itself.
func shortened(m machine.Machine, query string, best []found, most int) []found {
	if len(best) <= most {
		return best
	}
	rest := best[most:]
	best = best[:most]
	type cut struct {
		last found
		left int
	}
	var cuts []cut
	for _, f := range rest {
		i := slices.IndexFunc(cuts, func(c cut) bool { return c.last.key == f.key })
		if i < 0 {
			cuts = append(cuts, cut{f, 1})
		} else {
			cuts[i].left++
		}
	}
	out := best
	for _, c := range cuts {
		if way, ok := showAll(m, query, best, c.last, c.left); ok {
			out = append(out, way)
		}
	}
	return out
}

// showAll is the way to all that a list finds for the query, once there is more of it than is listed.
func showAll(m machine.Machine, query string, best []found, last found, left int) (found, bool) {
	it, ok := item(last.page, last.key)
	if !ok || !it.Searchable() {
		return found{}, false
	}
	all := it.Entries(m)
	if len(all) <= view.Searched {
		return found{}, false
	}
	// Its search looks at more than the names, so it is asked how many it has.
	count := len(sought(all, strings.ToLower(strings.TrimSpace(query))))
	listed := 0
	for _, other := range best {
		if other.key == last.key {
			listed++
		}
	}
	switch rest := count - listed; {
	case rest < 0, rest == 0:
		return found{}, false
	case rest == 1 && left == 1:
		return last, true
	}
	f := last
	f.isThing = true
	f.thing = thing{row: "show all", name: "Show all " + strconv.Itoa(count), look: "all"}
	return f, true
}
