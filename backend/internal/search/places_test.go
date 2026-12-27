package search

import (
	"encoding/json"
	"slices"
	"strings"
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
)

// Whatever is found is where its result leads, or opening it would show nothing: the item is on that page, and the row
// is in that list, or among the choices of that drawing.
func TestAResultLeadsToWhatIsThere(t *testing.T) {
	m := machinetest.MadeUp()
	shown := map[string]map[string]view.Item{}
	var queries []string
	for _, page := range pages.All {
		shown[page.Slug] = map[string]view.Item{}
		for _, section := range page.Show(m).Sections {
			for _, item := range section.Items {
				shown[page.Slug][item.Key] = item
				queries = append(queries, item.Label)
			}
		}
	}
	for _, thing := range names(m) {
		queries = append(queries, thing.found.thing.name)
	}
	rows := 0
	for _, query := range queries {
		for _, result := range Find(m, query).Results {
			at := result.Place
			if at.Key == "" {
				continue // the page itself
			}
			item, ok := shown[at.Page][at.Key]
			if !ok {
				t.Errorf("%q: %s leads to %+v, which isn't on the page", query, result.Label, at)
				continue
			}
			if at.Entry != "" {
				rows++
				if !hasRow(t, item, at.Entry) {
					t.Errorf("%q: %s leads to %+v, which has no such row", query, result.Label, at)
				}
			}
		}
	}
	if rows < 20 {
		t.Errorf("only %d results are rows", rows)
	}
}

func hasRow(t *testing.T, item view.Item, key string) bool {
	t.Helper()
	if item.Kind == view.List {
		return slices.ContainsFunc(item.Rows, func(row view.Entry) bool { return row.Key == key })
	}
	drawn, err := json.Marshal(item.Of)
	if err != nil {
		t.Fatal(err)
	}
	quoted, _ := json.Marshal(key)
	return strings.Contains(string(drawn), `"key":`+string(quoted))
}

// The chart and the setting of a battery are both called so. Without one, there is one result, which says why.
func TestWhatIsMissingIsFoundOnceAndSaysWhy(t *testing.T) {
	found := Find(machinetest.Without(machinetest.MadeUp(), "battery.charge", "battery"), "battery level").Results
	if len(found) != 1 || found[0].Missing != "No battery" {
		t.Errorf("it finds %+v", found)
	}
}
