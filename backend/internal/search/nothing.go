package search

import (
	"strings"

	"github.com/csfh/atmos/backend/internal/entering"
	"github.com/csfh/atmos/backend/internal/machine"
)

// nothingFound says what a search for a query that found nothing says. Keys that no shortcut has are said to be free, but
// only once the shortcuts were read, as that is what tells. Otherwise nothing matches the query.
func nothingFound(m machine.Machine, query string) (none string, free bool) {
	if keys, ok := entering.OnlyKeys(query); ok && m.Read("keys.shortcuts") {
		return unused(keys), true
	}
	return "Nothing matches “" + strings.TrimSpace(query) + "”", false
}

// unused says that keys are free.
func unused(keys string) string { return "No desktop shortcut uses " + keys }
