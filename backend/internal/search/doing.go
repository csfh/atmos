package search

import (
	"slices"
	"strings"
	"unicode/utf8"

	"github.com/csfh/atmos/backend/internal/machine"
)

// doing are the words of what people want to do with something that has a name: "uninstall firefox", "switch to tokyo
// night".
var doing = []string{
	"a", "an", "app", "apply", "change", "close", "connect", "delete", "disconnect", "edit", "eject", "end", "for",
	"forget", "from", "kill", "launch", "my", "of", "open", "pair", "quit", "remove", "restart", "run", "s", "set",
	"start", "stop", "switch", "the", "to", "uninstall", "unpair", "use",
}

// onlyThings are what is only done with a thing, and not with a setting.
var onlyThings = []string{"disconnect", "eject", "forget", "kill", "quit", "uninstall", "unpair"}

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
