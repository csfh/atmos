package search

import (
	"slices"
	"strings"
)

// misspelled is what is called what is asked for, but for a letter near the start of a word, or in a short one. Only
// names are looked at: among all that is told of them, some word is always close.
func misspelled(query string) []found {
	words := whole(query)
	means := func(asked, word string) bool { return strings.HasPrefix(word, asked) || slipped(asked, word) }
	var named []found
	for _, p := range allPlaces() {
		if allWords(words, func(asked string) bool {
			return slices.ContainsFunc(append(append([]string{}, p.label...), p.also...), func(w string) bool { return means(asked, w) })
		}) {
			named = append(named, p.found)
		}
	}
	if len(named) == 0 {
		return nil
	}
	var out []found
	for _, f := range search(words, means) {
		if slices.Contains(named, f) {
			out = append(out, f)
		}
	}
	return out
}
