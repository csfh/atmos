package pages

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
)

// Each page shows what testdata/pages.txt has of it for the made-up machine, but for the rows of its lists, which have a
// test of their own.
func TestPagesShowWhatTheyDid(t *testing.T) {
	shown, m := map[string]string{}, machinetest.MadeUp()
	for _, page := range All {
		shown[page.Slug] = machinetest.DescribePage(page.Show(m))
	}
	machinetest.Same(t, "testdata/pages.txt", shown)
}

// Before anything is read no page says anything that may turn out to be wrong.
func TestNothingIsSaidBeforeItIsRead(t *testing.T) {
	shown, m := map[string]string{}, machinetest.MadeUp()
	for name := range m.Readings {
		m = machinetest.With(m, name, metric.Reading{State: metric.Pending})
	}
	for _, page := range All {
		shown[page.Slug] = machinetest.DescribePage(page.Show(m))
	}
	machinetest.Same(t, "testdata/pending.txt", shown)
}
