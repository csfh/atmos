package search

import (
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/entering"
	"github.com/csfh/atmos/backend/internal/view"
)

// sought are the rows of one or of several lists that have every word of a query, as the search of a list finds them.
// Shortcuts are found by their keys, the ones with just these first: when the keys are whole, or the query is only keys,
// nothing else is. If none has every word, those that do but for a typo, and if none of those, those whose title is
// nearly called that.
func sought(all []view.Entry, query string) []view.Entry {
	chord, isChord := chordOfRows(all, query)
	var begun []rowRank
	if isChord {
		begun = rowsByKeys(all, chord)
	}
	whole := rowsWhole(begun)
	if len(whole) > 0 || len(begun) == 0 && isChord && (chord.IsSure() || onlyKeys(query)) {
		return pickRows(all, whole)
	}
	// What is half typed may become a key or a word.
	found := make([]int, 0, len(begun))
	for _, r := range begun {
		found = append(found, r.index)
	}
	for i, row := range all {
		if matchesRow(row, query) && !slices.Contains(found, i) {
			found = append(found, i)
		}
	}
	if len(found) > 0 || query == "" {
		return pickRows(all, found)
	}
	if single, ok := entering.SingleKey(query); ok {
		if byKey := rowsByKeys(all, single); len(byKey) > 0 {
			return pickRows(all, indexesOf(byKey))
		}
	}
	return nearRows(all, query)
}

// indexesOf are the indexes of rows that were ranked, in their order.
func indexesOf(ranked []rowRank) []int {
	out := make([]int, 0, len(ranked))
	for _, r := range ranked {
		out = append(out, r.index)
	}
	return out
}

// nearRows are the rows that nearly have the query, as a typo would have it, or else those whose title resembles it.
func nearRows(all []view.Entry, query string) []view.Entry {
	var near []view.Entry
	for _, row := range all {
		if nearly(soughtText(row), query) {
			near = append(near, row)
		}
	}
	if len(near) > 0 {
		return near
	}
	for _, row := range all {
		if resembles(row.Title, query) {
			near = append(near, row)
		}
	}
	return near
}

// matchesRow is whether a row has every word of a query, as they are in what it says.
func matchesRow(row view.Entry, query string) bool {
	text := soughtText(row)
	return query == "" || allWords(strings.Fields(query), func(word string) bool { return strings.Contains(text, word) })
}

// soughtText is what a row says, in lower case: its title, its detail, its value and its keys, with the keys written both
// ways, as "Super + Q" is typed "super+q" too.
func soughtText(row view.Entry) string {
	keys := strings.Join(row.Keys, " ")
	amount := ""
	if row.Amount != nil {
		amount = *row.Amount
	}
	said := []string{row.Title, row.Detail.String(), row.Value, amount, row.Exact, keys, strings.ReplaceAll(keys, " + ", "+")}
	return strings.ToLower(strings.Join(said, " "))
}
