package search

import (
	"slices"
	"strconv"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
)

// shortened is the best of what was found, and after them a way to the rest in each list that has more. It takes the
// room of one, so where only one is left that is there itself.
func shortened(m machine.Machine, query string, best []found, most int) []found {
	if len(best) <= most {
		return best
	}
	best, rest := best[:most:most], best[most:]
	var cuts []cut
	for _, f := range rest {
		list := searchedIn(f)
		if i := slices.IndexFunc(cuts, func(c cut) bool { return c.list == list }); i >= 0 {
			cuts[i].left++
			continue
		}
		cuts = append(cuts, cut{list: list, first: f, left: 1})
	}
	out := best
	for _, c := range cuts {
		listed := 0
		for _, f := range best {
			if searchedIn(f) == c.list {
				listed++
			}
		}
		if way, ok := c.wayOn(m, query, listed); ok {
			out = append(out, way)
		}
	}
	return out
}

// cut is what a list has found that there was no room for: the first of it, and how many there are.
type cut struct {
	list  string
	first found
	left  int
}

// wayOn is the way to all that the list finds for the query, once that is more than the listed ones.
func (c cut) wayOn(m machine.Machine, query string, listed int) (found, bool) {
	it, ok := item(c.first.page, c.list)
	if !ok || !it.Searchable() {
		return found{}, false
	}
	all := it.Entries(m)
	if len(all) <= view.Searched {
		return found{}, false
	}
	for _, other := range itemsAlong(c.first.page, c.list) {
		all = append(all, other.Entries(m)...)
	}
	// Its search looks at more than the names, so it is asked how many it has.
	count := len(sought(all, strings.ToLower(strings.TrimSpace(query))))
	switch rest := count - listed; {
	case rest <= 0:
		return found{}, false
	case rest == 1 && c.left == 1:
		return c.first, true
	}
	f := c.first
	f.key, f.isThing = c.list, true
	f.thing = thing{row: "show all", name: "Show all " + strconv.Itoa(count), look: "all"}
	return f, true
}

// searchedIn is the key of the list whose search finds this: that which it is in, or the one that this goes along with.
func searchedIn(f found) string {
	if it, ok := item(f.page, f.key); ok && it.Along() != "" {
		return it.Along()
	}
	return f.key
}

// itemsAlong are the lists of a page that the search of this one looks through, too.
func itemsAlong(page, list string) []pages.Item {
	var all []pages.Item
	for _, p := range pages.All {
		if p.Slug != page {
			continue
		}
		for _, section := range p.Sections {
			for _, it := range section.Items {
				if it.Along() == list {
					all = append(all, it)
				}
			}
		}
	}
	return all
}
