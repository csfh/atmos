package rows

import (
	"strings"
	"unicode/utf8"

	"github.com/csfh/atmos/backend/internal/view"
)

// sharing is which row has a single shortcut for something, and may get another, by what they do.
type sharing map[string]int

// join adds the keys of a row to those of one that does the same, and says whether it did. What does more than its name
// says shares only with what does all of that, too, and what was added here stays by itself, as it can be changed.
func (s sharing) join(rows []view.Entry, row view.Entry) bool {
	if row.Code != "" {
		return false
	}
	does := row.Title + "\x00" + row.Detail.String()
	if at, ok := s[does]; ok {
		delete(s, does)
		if both := append(rows[at].Keys[:1:1], row.Keys...); isLine(row.Title, both) {
			rows[at].Keys = both
			return true
		}
	}
	s[does] = len(rows)
	return false
}

// isLine is whether a name is still read in one line with all of these keys after it, also in a narrow window or
// terminal. Each key is drawn with some room around it.
func isLine(name string, shortcuts []string) bool {
	const most = 54
	signs := utf8.RuneCountInString(name)
	for _, shortcut := range shortcuts {
		for key := range strings.SplitSeq(shortcut, " + ") {
			signs += utf8.RuneCountInString(key) + 2
		}
	}
	return signs <= most
}
