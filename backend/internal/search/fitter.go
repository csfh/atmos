package search

import (
	"slices"
	"strings"
)

// fitter tests the words of a query against the words of a place, by the way that means them.
type fitter struct {
	query []string
	means means
}

// has is whether one of these lists of words has a word that the asked one means.
func (f fitter) has(among [][]string, asked string) bool {
	for _, words := range among {
		if slices.ContainsFunc(words, func(w string) bool { return f.means(asked, w) }) {
			return true
		}
	}
	return false
}

// all is whether every word of the query is had by one of these lists of words.
func (f fitter) all(among ...[]string) bool {
	return allWords(f.query, func(asked string) bool { return f.has(among, asked) })
}

// some is whether one word of the query is had by one of these lists of words.
func (f fitter) some(among ...[]string) bool {
	return anyWord(f.query, func(asked string) bool { return f.has(among, asked) })
}

// named is whether the query is a name, word for word, where a plural may be typed as the singular: "themes" is the
// theme.
func (f fitter) named(label []string) bool {
	return len(label) == len(f.query) && allPairs(f.query, label, func(asked, word string) bool {
		return asked == word || strings.TrimSuffix(asked, "s") == word && strings.HasSuffix(asked, "s")
	})
}

// said is whether every word of a text is one that the query means: "Window border" for "border windows".
func (f fitter) said(text string) bool {
	return allWords(plain(text), func(word string) bool {
		return anyWord(f.query, func(asked string) bool { return f.means(asked, word) })
	})
}

// rank is how well a place fits the query, from 0, and whether it fits at all.
func rank(p place, about []string, query []string, means means) (int, bool) {
	f := fitter{query, means}
	switch {
	// "Themes" is the theme before what else has themes in its name.
	case f.named(p.label):
		return 0, true
	case len(query) > 0 && len(p.label) > 0 && means(query[0], p.label[0]) && f.all(p.label):
		return 0, true
	// "Window border" is the border before what else there is of windows and borders.
	case p.found.hasKey && f.said(p.found.label) && f.all(p.label, p.also, p.page):
		return 0, true
	}
	own := [][]string{p.label, p.also, about}
	for n := 1; n <= 3; n++ {
		if f.all(own[:n]...) {
			return n, true
		}
	}
	if f.all(p.label, p.also, about, p.page) && f.some(p.label, p.also) {
		return 4, true
	}
	return 0, false
}

// allPairs is whether two lists of words are alike, word for word, by the test.
func allPairs(a, b []string, test func(string, string) bool) bool {
	for i := range a {
		if !test(a[i], b[i]) {
			return false
		}
	}
	return true
}
