package search

import (
	"math"
	"slices"
	"sort"
	"strings"
	"unicode/utf8"
)

// closest is the places that have the most telling words of a query, for one that no place has all of: of "change
// wallpaper" that is the wallpaper. The fewer places have a word, the more it tells.
func closest(query []string) []found {
	places := allPlaces()
	fits := make([]float64, len(places))
	for _, asked := range query {
		if utf8.RuneCountInString(asked) < 3 || isAside(asked) {
			continue
		}
		parts := make([]float64, len(places))
		for i, p := range places {
			parts[i] = partOf(p, asked)
		}
		// Not by as much as it is rarer, or a word in one description would beat two names.
		rare := math.Sqrt(float64(countAbove(parts, 0)))
		for i, part := range parts {
			if part > 0 {
				fits[i] += part / rare
			}
		}
	}
	best := 0.0
	for _, fit := range fits {
		best = math.Max(best, fit)
	}
	type scored struct {
		place found
		fit   float64
	}
	var all []scored
	for i, fit := range fits {
		if fit > 0 && fit >= best*0.6 {
			all = append(all, scored{places[i].found, fit})
		}
	}
	// Pages are listed before settings.
	sort.SliceStable(all, func(i, j int) bool {
		if all[i].place.hasKey != all[j].place.hasKey {
			return !all[i].place.hasKey
		}
		return all[i].fit > all[j].fit
	})
	var out []found
	for _, s := range all {
		out = append(out, s.place)
	}
	if len(out) > most {
		out = out[:most]
	}
	return out
}

// partOf is how much a place has of a word: all of its name, a little less of what else it is called, and least of
// what its description says.
func partOf(p place, asked string) float64 {
	switch {
	case hasPrefixIn(p.label, asked):
		return 1
	// Of two that fit alike, the one that is called so.
	case hasPrefixIn(p.also, asked):
		return 0.95
	case hasPrefixIn(p.about, asked):
		return 0.5
	}
	return 0
}

// hasPrefixIn is whether one of the words begins with the asked one.
func hasPrefixIn(words []string, asked string) bool {
	return slices.ContainsFunc(words, func(word string) bool { return strings.HasPrefix(word, asked) })
}

func countAbove(values []float64, least float64) int {
	n := 0
	for _, v := range values {
		if v > least {
			n++
		}
	}
	return n
}
