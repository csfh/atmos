package pages

import (
	"slices"
	"testing"

	"github.com/csfh/atmos/backend/internal/view"
)

// itemsOf are all the items of a page, in order, whatever section they are in.
func itemsOf(p Page) []Item {
	var all []Item
	for _, section := range p.Sections {
		all = append(all, section.Items...)
	}
	return all
}

// linksOf are the pages that a page links to, in the order they are on it.
func linksOf(slug string) []string {
	page, _ := Named(slug)
	var out []string
	for _, item := range itemsOf(page) {
		if item.kind == view.Link {
			out = append(out, item.page)
		}
	}
	return out
}

// The ways to other pages are in one place on every page: together, and last.
func TestLinksAreAtTheEnd(t *testing.T) {
	for _, page := range All {
		for i, section := range page.Sections {
			links := 0
			for _, item := range section.Items {
				if item.kind == view.Link {
					links++
				}
			}
			related := section.Title == "Related"
			want := 0
			if related {
				want = len(section.Items)
			}
			if links != want {
				t.Errorf("%s, %q has %d links of %d items", page.Slug, section.Title, links, len(section.Items))
			}
			if related && i+1 != len(page.Sections) {
				t.Errorf("%s: Related is not last", page.Slug)
			}
		}
	}
}

// Who follows a link finds one back on the other page, and links are in the order of the sidebar.
func TestLinksGoBothWays(t *testing.T) {
	// Below hundreds of rows nobody would see them.
	long := []string{"applications", "software", "changes"}
	order := func(slug string) int {
		return slices.IndexFunc(All, func(page Page) bool { return page.Slug == slug })
	}
	for _, page := range All {
		links := linksOf(page.Slug)
		sorted := slices.IsSortedFunc(links, func(a, b string) int { return order(a) - order(b) })
		if !sorted {
			t.Errorf("%s: links %v are not in the order of the sidebar", page.Slug, links)
		}
		for _, to := range links {
			if !slices.Contains(long, to) && !slices.Contains(linksOf(to), page.Slug) {
				t.Errorf("%s doesn't link to %s", to, page.Slug)
			}
		}
	}
}
