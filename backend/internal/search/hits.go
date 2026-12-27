package search

import (
	"slices"
	"sort"
	"strings"
)

// most is how many settings a search lists, after the pages.
const most = 24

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
