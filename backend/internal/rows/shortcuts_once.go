package rows

import (
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/metric"
)

// tellOnce leaves one row for keys that do several things at once, each of which says what the others do. It is the
// one that was added here, or else the one that tells the most: what other keys do, too, is told apart by the others.
func tellOnce(all []metric.Row) []metric.Row {
	type rank struct {
		row   string
		order []int
	}
	best := map[string]rank{}
	for _, r := range all {
		also, _ := r["also"].([]string)
		if len(also) == 0 {
			continue
		}
		asOften := 0
		for _, other := range all {
			if other.Text("does") == r.Text("does") {
				asOften++
			}
		}
		order := []int{boolInt(!hasText(r, "command")), boolInt(!hasText(r, "group")), asOften}
		key := together(r)
		if had, ok := best[key]; !ok || slices.Compare(order, had.order) < 0 {
			best[key] = rank{r.Text("id"), order}
		}
	}
	var out []metric.Row
	for _, r := range all {
		if also, _ := r["also"].([]string); len(also) == 0 || best[together(r)].row == r.Text("id") {
			out = append(out, r)
		}
	}
	return out
}

// together is the keys of a shortcut with all that it does, so that those that do the same are found.
func together(r metric.Row) string {
	also, _ := r["also"].([]string)
	does := append(slices.Clone(also), r.Text("does"))
	slices.Sort(does)
	return r.Text("keys") + "\x00" + strings.Join(does, "\x00")
}

// hasText is whether a row has a column with text in it.
func hasText(r metric.Row, column string) bool {
	_, ok := r[column].(string)
	return ok
}
