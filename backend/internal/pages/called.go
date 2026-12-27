package pages

import (
	"strconv"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// called is what a value is called where it is chosen.
func called(m machine.Machine, of metric.Metric, v any) string {
	text, _ := v.(string)
	switch of.Name {
	case "dock.apps":
		return names(text, ", ", "No apps", func(id string) string { return appName(m, id) })
	case "atmos.favorites":
		return names(text, " ", "None", Label)
	case "atmos.list_orders":
		return names(text, ", ", "None", sorted)
	}
	return words.Value(of, v, m.Home)
}

// names are what is in a text in the words of the pages, without what they don't know.
func names(text, between, none string, name func(string) string) string {
	var all []string
	for part := range strings.SplitSeq(text, between) {
		if said := name(part); said != "" {
			all = append(all, said)
		}
	}
	if len(all) == 0 {
		return none
	}
	return strings.Join(all, ", ")
}

func appName(m machine.Machine, id string) string {
	for _, app := range m.Rows("apps.installed") {
		if app.Text("id") == id {
			return app.Text("name")
		}
	}
	return id
}

// sorted is the list in "software.packages 1" and what it is sorted by, as its page has both.
func sorted(order string) string {
	table, number, _ := strings.Cut(order, " ")
	by, err := strconv.Atoi(number)
	if err != nil {
		return ""
	}
	for _, page := range All {
		for item := range page.items {
			if item.kind == view.List && item.metric() == table && by >= 0 && by < len(item.list.Orders) {
				return page.Label + " by " + strings.ToLower(item.list.Orders[by])
			}
		}
	}
	return ""
}
