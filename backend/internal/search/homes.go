package search

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
)

// sumsUp are the pages that show what others have, and so come after those that have a thing on their own.
var sumsUp = []string{"monitor", "diagnostics", "sentinel", "home", "favorites"}

// homeOf is where a table is at home: not on a page that sums up others, unless it is only there. Where it has a row of
// its own comes before a drawing that is made of it, such as the preview of the desktop.
func homeOf(metric string) (found, bool) {
	order := make([]string, 0, len(pages.All))
	for _, p := range pages.All {
		if !slices.Contains(sumsUp, p.Slug) {
			order = append(order, p.Slug)
		}
	}
	order = append(order, sumsUp...)
	// What is drawn is at home where it chooses the metric, and a list where it has the metric as its table.
	isOwn := func(it pages.Item) bool {
		switch it.Kind() {
		case view.Drawing:
			chosen, _, ok := it.Chooses()
			return ok && chosen == metric
		case view.List:
			return it.Metrics()[0] == metric
		}
		return true
	}
	if f, ok := findHome(order, metric, isOwn); ok {
		return f, true
	}
	return findHome(order, metric, func(pages.Item) bool { return true })
}

// findHome is the first item of the pages in this order that shows the metric, and that the test takes.
func findHome(order []string, metric string, test func(pages.Item) bool) (found, bool) {
	return findItem(order, func(it pages.Item) bool { return slices.Contains(it.Metrics(), metric) && test(it) })
}

// findItem is the first item of the pages in this order that the test takes.
func findItem(order []string, test func(pages.Item) bool) (found, bool) {
	for _, slug := range order {
		for _, p := range pages.All {
			if p.Slug != slug {
				continue
			}
			for _, section := range p.Sections {
				for _, it := range section.Items {
					if test(it) {
						return found{page: slug, key: it.Key(), hasKey: true, label: p.Label, section: section.Title}, true
					}
				}
			}
		}
	}
	return found{}, false
}
