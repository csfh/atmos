package search

import (
	"slices"
	"sort"
	"strings"
	"unicode/utf8"

	"github.com/csfh/atmos/backend/internal/entering"
	"github.com/csfh/atmos/backend/internal/machine"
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
