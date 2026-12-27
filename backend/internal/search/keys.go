package search

import (
	"slices"
	"sort"
	"strings"

	"github.com/csfh/atmos/backend/internal/entering"
	"github.com/csfh/atmos/backend/internal/view"
)

// onlyKeys is whether a query can only be keys, and no words: then nothing but the shortcuts that have them is found.
func onlyKeys(query string) bool {
	_, ok := entering.OnlyKeys(query)
	return ok
}

// bestRank is the best rank of the keys of one thing, or of one row, that a chord fits. Ok is false when none of them does.
func bestRank(chord entering.Chord, keys []string) (int, bool) {
	best, found := 0, false
	for _, combination := range keys {
		if rank, ok := chord.Rank(combination); ok && (!found || rank < best) {
			best, found = rank, true
		}
	}
	return best, found
}

// keyRank ranks a shortcut by a chord, and only one that has these keys whole is ranked as found: one that only begins
// like them is not, as "super a" is not "Super + F".
func keyRank(chord entering.Chord) func(named) (int, bool) {
	return func(n named) (int, bool) {
		if n.found.thing.look != "keys" {
			return 0, false
		}
		best, ok := bestRank(chord, strings.Split(n.found.thing.of, " or "))
		return best, ok && best < 2
	}
}

// rowRank is a row of a list, by its index, and how well its keys fit a chord.
type rowRank struct {
	index, rank int
}

// rowsByKeys are the rows whose keys fit a chord, best first, in the order of the list for those that fit alike.
func rowsByKeys(all []view.Entry, chord entering.Chord) []rowRank {
	var out []rowRank
	for i, row := range all {
		if rank, ok := bestRank(chord, row.Keys); ok {
			out = append(out, rowRank{i, rank})
		}
	}
	sort.SliceStable(out, func(a, b int) bool { return out[a].rank < out[b].rank })
	return out
}

// chordOfRows is the chord of a query, when some row of the lists has keys to look at.
func chordOfRows(all []view.Entry, query string) (entering.Chord, bool) {
	if !slices.ContainsFunc(all, func(row view.Entry) bool { return len(row.Keys) > 0 }) {
		return nil, false
	}
	return entering.ChordOf(query)
}

// rowsWhole are the indexes of the rows that have their keys whole, which is a rank below 2.
func rowsWhole(ranked []rowRank) []int {
	var out []int
	for _, r := range ranked {
		if r.rank < 2 {
			out = append(out, r.index)
		}
	}
	return out
}

// pickRows are the rows at these indexes, in the order of the indexes.
func pickRows(all []view.Entry, indexes []int) []view.Entry {
	out := make([]view.Entry, 0, len(indexes))
	for _, i := range indexes {
		out = append(out, all[i])
	}
	return out
}
