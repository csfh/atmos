package search

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/entering"
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
)

// nothingFound says what a search for a query that found nothing says. Keys that no shortcut has are said to be free, but
// only once the shortcuts were read, as that is what tells. Otherwise nothing matches the query.
func nothingFound(m machine.Machine, query string) (none string, free bool) {
	if keys, ok := entering.OnlyKeys(query); ok && m.Read("keys.shortcuts") {
		return unused(keys), true
	}
	return noMatch(query), false
}

// unused says that keys are free.
func unused(keys string) string { return "No desktop shortcut uses " + keys }

// inPackages is where to look for what can be installed. There are too many packages to read all of them for each search.
func inPackages(query string) *view.Result {
	place := view.Place{Page: "software", Key: "list software.packages", Find: strings.TrimSpace(query)}
	return &view.Result{Label: "Search packages", Kind: "thing", Page: place.Page, At: pageLabel(place.Page), Place: place, All: true}
}

// noMatch says that a list or a menu has nothing like it.
func noMatch(query string) string { return "Nothing matches “" + strings.TrimSpace(query) + "”" }
