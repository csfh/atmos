package rows

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/view"
)

// group begins at a row: its place, what tells it from the others, and its title.
type group struct {
	at          int
	name, title string
}

// head puts a heading above the first row of each group. Of a single group there is nothing to tell apart.
func head(all []view.Entry, groups []group) {
	if len(groups) < 2 {
		return
	}
	for _, g := range groups {
		all[g.at].Heading = &view.Entry{Key: "heading " + g.name, Title: g.title}
	}
}

// Lone takes away the heading of the only group there is.
func Lone(all []view.Entry) {
	headed := func(e view.Entry) bool { return e.Heading != nil }
	first := slices.IndexFunc(all, headed)
	if first >= 0 && !slices.ContainsFunc(all[first+1:], headed) {
		all[first].Heading = nil
	}
}
