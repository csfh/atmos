package search

import (
	"math"
	"slices"
	"sort"
	"strings"
	"unicode/utf8"

	"github.com/csfh/atmos/backend/internal/pages"
)

// most is how many settings a search lists, after the pages.
const most = 24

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
	named := fit(about)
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

// fitting is what fits a query, where every word of it is in the place.
func fitting(query string) []found { return fit(query) }

// fit is the pages and settings that have every word of the query. With no word at all, every page.
func fit(query string) []found {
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

// startsWith is whether the word begins with the asked one.
func startsWith(asked, word string) bool { return strings.HasPrefix(word, asked) }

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

// allWords is whether the test says yes of every word, which is so of none at all.
func allWords(words []string, test func(string) bool) bool {
	for _, word := range words {
		if !test(word) {
			return false
		}
	}
	return true
}

// anyWord is whether the test says yes of one word at least.
func anyWord(words []string, test func(string) bool) bool {
	return slices.ContainsFunc(words, test)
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

// hit is a place that a search found, with how well it fits.
type hit struct {
	found found
	// setting is whether it is a setting, and not a page.
	setting bool
	// exact is whether it is called just what is asked for.
	exact bool
	// rank is how well it fits, from 0.
	rank int
	// notWhole and notMostly are whether its words only begin the query, and whether it is not the meaning of its word.
	notWhole, notMostly bool
}

// search finds what has every word of the query by the way that means them, from the best fit. Whole words come first:
// "ai" is what one page is about, and how "airpods" begins.
func search(query []string, means means) []found {
	places := allPlaces()
	named := anyNamedSetting(places, query, means)
	var hits []hit
	for _, p := range places {
		if h, ok := hitFor(p, named, query, means); ok {
			hits = append(hits, h)
		}
	}
	// Pages come first. But a setting that is called just that is what is meant, rather than a page that only tells of
	// it, or that it is on.
	exactPages := exactPagesOf(hits)
	pageFirst := func(p place) bool { return pageFirstOf(p, hits, exactPages, query, means) }
	settingsFirst := len(exactPages) > 0 && !slices.ContainsFunc(places, pageFirst)
	sort.SliceStable(hits, func(i, j int) bool { return hitLess(hits[i], hits[j], settingsFirst) })
	return finish(hits)
}

// anyNamedSetting is whether a setting is called just what is asked for, so that the words of what is about it count
// less.
func anyNamedSetting(places []place, query []string, means means) bool {
	for _, p := range places {
		if r, ok := rank(p, p.closely, query, means); p.found.hasKey && ok && r <= 1 {
			return true
		}
	}
	return false
}

// hitFor is how well a place is found by the query, and whether it is at all.
func hitFor(p place, named bool, query []string, means means) (hit, bool) {
	whole := allWords(query, func(asked string) bool { return slices.Contains(p.label, asked) || slices.Contains(p.also, asked) })
	mostly := len(query) == 1 && len(p.also) > 0 && p.also[0] == query[0]
	about := p.about
	if named && p.found.hasKey {
		about = p.closely
	}
	r, ok := rank(p, about, query, means)
	if !ok {
		return hit{}, false
	}
	exact := p.found.hasKey && isAllOf(p.label, query)
	return hit{p.found, p.found.hasKey, exact, r, !whole, !mostly}, true
}

// exactPagesOf are the pages of the hits that are called just what is asked for.
func exactPagesOf(hits []hit) []string {
	var pages []string
	for _, h := range hits {
		if h.exact {
			pages = append(pages, h.found.page)
		}
	}
	return pages
}

// pageFirstOf is whether a page comes before the settings: it is found, and what it is called is the query, or what it is
// also called, and no setting of it is called just that.
func pageFirstOf(p place, hits []hit, exactPages []string, query []string, means means) bool {
	if p.found.hasKey {
		return false
	}
	f := fitter{query, means}
	if !(f.all(p.label) || f.all(p.also) && !slices.Contains(exactPages, p.found.page)) {
		return false
	}
	return slices.ContainsFunc(hits, func(h hit) bool { return h.found == p.found })
}

// hitLess is the order of hits: settings first if they are meant, then what is exact, then how well it fits, then
// whole words, then what the word means.
func hitLess(a, b hit, settingsFirst bool) bool {
	keys := func(h hit) [5]int {
		return [5]int{toInt(h.setting != settingsFirst), toInt(!h.exact), h.rank, toInt(h.notWhole), toInt(h.notMostly)}
	}
	ka, kb := keys(a), keys(b)
	for i := range ka {
		if ka[i] != kb[i] {
			return ka[i] < kb[i]
		}
	}
	return false
}

// toInt is 1 for yes and 0 for no, so that a yes sorts after a no.
func toInt(yes bool) int {
	if yes {
		return 1
	}
	return 0
}

// finish drops the lists that a page is all about, by the same name, and cuts the settings to most of them.
func finish(hits []hit) []found {
	pagesFound := map[string]bool{}
	for _, h := range hits {
		if !h.setting {
			pagesFound[h.found.page] = true
		}
	}
	kept := hits[:0:0]
	for _, h := range hits {
		if itsList(h.found) && pagesFound[h.found.page] {
			continue
		}
		kept = append(kept, h)
	}
	pageCount := 0
	for _, h := range kept {
		if !h.setting {
			pageCount++
		}
	}
	var out []found
	for i, h := range kept {
		if i >= pageCount+most {
			break
		}
		out = append(out, h.found)
	}
	return out
}

// itsList is whether a found list is the list that its page is all about, by the same name.
func itsList(f found) bool {
	return f.hasKey && strings.HasPrefix(f.key, "list ") && f.label == pageLabel(f.page)
}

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
