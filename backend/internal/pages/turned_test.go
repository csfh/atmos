package pages

import (
	"fmt"
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// firstOf is the first row of a list on a page, when so many sensors and packages are there and the lists are in these
// orders.
func firstOf(t *testing.T, slug, list string, count int, orders string) view.Entry {
	t.Helper()
	m := machinetest.Value(machinetest.MadeUp(), "atmos.list_orders", orders)
	var packages, services []metric.Row
	for i := range count {
		packages = append(packages, metric.Row{
			"name": fmt.Sprintf("package-%02d", i), "version": "1", "about": "", "source": "Arch", "size": float64(i),
		})
		services = append(services, metric.Row{
			"name": fmt.Sprintf("s%02d.service", i), "title": fmt.Sprintf("s%02d", i), "about": "", "state": "running",
			"running": true, "failed": false, "at_start": i == count-1, "can_enable": i > 0,
		})
	}
	m = machinetest.Table(machinetest.Table(m, "software.packages", packages...), "services.user", services...)
	page, _ := Named(slug)
	for _, section := range page.Show(m).Sections {
		for _, item := range section.Items {
			if item.Key == list {
				return item.Rows[0]
			}
		}
	}
	t.Fatalf("%s has no %s", slug, list)
	return view.Entry{}
}

func TestAListIsInTheOrderThatWasChosen(t *testing.T) {
	for _, c := range []struct {
		slug, list, orders string
		count              int
		first              string
	}{
		{"software", "list software.packages", "", 12, "package-00"},
		{"software", "list software.packages", "software.packages 1", 12, "package-11"},
		{"software", "list software.packages", "services.user 1", 12, "package-00"},
		// One that can't be, as of an Atmos that had more of them.
		{"software", "list software.packages", "software.packages 7", 12, "package-00"},
		// So short, it has no search and nothing to sort it by.
		{"software", "list software.packages", "software.packages 1", 5, "package-00"},
		// What is on comes first.
		{"services", "list services.user", "services.user 2", 12, "s11"},
	} {
		if first := firstOf(t, c.slug, c.list, c.count, c.orders); first.Title != c.first {
			t.Errorf("%d rows of %s with %q begin with %s, want %s", c.count, c.list, c.orders, first.Title, c.first)
		}
	}
}

// A page has to be told again once its list is turned.
func TestAPageWithOrdersFollowsThem(t *testing.T) {
	for _, page := range All {
		sorts, follows := false, false
		for item := range page.items {
			sorts = sorts || item.list != nil && len(item.list.Orders) > 0
		}
		for _, name := range page.Metrics() {
			follows = follows || name == turnedLists
		}
		if sorts != follows {
			t.Errorf("%s has lists to sort: %v, follows how they are: %v", page.Slug, sorts, follows)
		}
	}
}
