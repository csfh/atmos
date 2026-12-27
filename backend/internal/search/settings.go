package search

import (
	"slices"
	"sort"
	"strings"

	"github.com/csfh/atmos/backend/internal/pages"
)

// lookFor is what is found for a query as it is typed. "Move the bar" is not about the apps in "the" dock. As the last
// word it may become "theme".
func lookFor(query string) []found {
	words := strings.Fields(query)
	last := len(words) - 1
	var said []string
	for i, word := range words {
		if i == last || !strings.EqualFold(word, "the") {
			said = append(said, word)
		}
	}
	query = strings.Join(said, " ")
	all := whole(query)
	list := lookForSubject(subject(query))
	// "Restore settings" is about what has both words, though most of what is found is a setting.
	if subject(query) != query {
		sort.SliceStable(list, func(i, j int) bool { return calledBy(list[i], all) && !calledBy(list[j], all) })
	}
	return list
}

// calledBy is whether a place is called every word of the query, by its name or by what else it is called.
func calledBy(f found, all []string) bool {
	for _, p := range allPlaces() {
		if p.found != f {
			continue
		}
		return allWords(all, func(asked string) bool { return slices.Contains(p.label, asked) || slices.Contains(p.also, asked) })
	}
	return false
}

// lookForSubject is what is found for a query without what says what is looked for, in the first of these ways that
// finds anything.
func lookForSubject(query string) []found {
	list := meant(query)
	if len(list) == 0 {
		list = by(query, []means{mistyped})
	}
	if len(list) == 0 {
		list = misspelled(query)
	}
	if len(list) == 0 {
		list = closest(joined(whole(query)))
	}
	return list
}

// finding is what is found for a query without the words that only say what is looked for: "wifi settings" is "wifi".
// It is the same without what only has the most of it, or has it but for a typo.
func finding(query string) []found { return meant(subject(query)) }

// meant is what fits a query. Where that only tells of it, what is called so without the words that say that somebody
// wants to do something: "change password" is the password, and not what else makes changes without one.
func meant(query string) []found {
	direct := fitting(query)
	if anyCalled(direct, query) {
		return direct
	}
	// "Why does my screen turn off" is about a screen that turns off, not about any screen.
	asked := withoutWords(query, func(word string) bool { return slices.Contains(asking, word) })
	if asked != query && len(plain(asked)) > 0 {
		if named := fitting(asked); anyCalled(named, asked) {
			return named
		}
	}
	about := withoutWords(query, isAside)
	if about == query || len(plain(about)) == 0 {
		return direct
	}
	named := fitting(about)
	if !anyCalled(named, about) {
		// It begins "settings", which most of these are.
		fields := strings.Fields(query)
		if len(fields) > 0 && strings.EqualFold(fields[0], "set") && len(named) > 0 {
			return named
		}
		return direct
	}
	// The setting is what to do something with, and not a page that only tells of it, nor any page where a setting is
	// called just that.
	said := plain(about)
	exact := func(f found) bool {
		return f.hasKey && allWords(plain(f.label), func(word string) bool { return slices.Contains(said, word) })
	}
	exactAny := slices.ContainsFunc(named, exact)
	return slices.DeleteFunc(named, func(f found) bool {
		return !f.hasKey && (exactAny || !anyCalled([]found{f}, about))
	})
}

// withoutWords is a query without the words that the test says of, joined as they were.
func withoutWords(query string, test func(string) bool) string {
	var kept []string
	for word := range strings.FieldsSeq(query) {
		if !test(strings.ToLower(word)) {
			kept = append(kept, word)
		}
	}
	return strings.Join(kept, " ")
}

// fitting is the pages and settings that have every word of the query. With no word at all, every page.
func fitting(query string) []found {
	if len(plain(query)) == 0 {
		var out []found
		for _, p := range pages.All {
			out = append(out, pageFound(p.Slug, p.Label))
		}
		return out
	}
	// The middle of a word is only looked at when no word begins like that.
	return by(query, []means{startsWith, within})
}

// anyCalled is whether one of these pages and settings is called what is asked for, or also called that. The others only
// tell of it.
func anyCalled(found []found, query string) bool {
	query = subject(query)
	parts, whole := plain(query), whole(query)
	ways := [][]string{joined(whole), whole, parts}
	begins := func(words []string, asked string) bool {
		return slices.ContainsFunc(words, func(word string) bool { return strings.HasPrefix(word, asked) })
	}
	for _, p := range allPlaces() {
		if !slices.Contains(found, p.found) {
			continue
		}
		own := func(asked string) bool { return begins(p.label, asked) || begins(p.also, asked) }
		fits := func(words []string) bool {
			return slices.ContainsFunc(words, own) && allWords(words, func(w string) bool { return own(w) || begins(p.page, w) })
		}
		if slices.ContainsFunc(ways, fits) {
			return true
		}
	}
	return false
}

// by is what has every word of the query, in the first of these ways that finds anything.
func by(query string, ways []means) []found {
	parts, whole := plain(query), whole(query)
	joined := joined(whole)
	// Mostly they are the same.
	queries := [][]string{joined, whole, parts}
	queries = slices.CompactFunc(queries, slices.Equal)
	for _, way := range ways {
		for _, q := range queries {
			if found := search(q, way); len(found) > 0 {
				return found
			}
		}
	}
	return nil
}
