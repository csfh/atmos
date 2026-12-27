package search

import "testing"

// at is a page or a setting that a search found first: the slug of its page, and its label.
type at struct{ page, label string }

// firstOf is what the search finds first for a query, and whether it finds anything.
func firstOf(query string) (at, bool) {
	list := lookFor(query)
	if len(list) == 0 {
		return at{}, false
	}
	return at{list[0].page, list[0].label}, true
}

// labelsOf are the labels of what the search finds for a query, in order.
func labelsOf(query string) []string {
	var labels []string
	for _, f := range lookFor(query) {
		labels = append(labels, f.label)
	}
	return labels
}

// expectFirst is that the search finds this page or setting first for the query.
func expectFirst(t *testing.T, query, page, label string) {
	t.Helper()
	got, ok := firstOf(query)
	if !ok || got != (at{page, label}) {
		t.Errorf("%s: first is %v (found %v), want %s %s", query, got, ok, page, label)
	}
}

// expectNone is that the search finds nothing for the query.
func expectNone(t *testing.T, query string) {
	t.Helper()
	if got, ok := firstOf(query); ok {
		t.Errorf("%s: first is %v, want nothing", query, got)
	}
}

// expectFound is that the search finds this page or setting among those found for the query.
func expectFound(t *testing.T, query, page, label string) {
	t.Helper()
	for _, f := range lookFor(query) {
		if f.page == page && f.label == label {
			return
		}
	}
	t.Errorf("%s: %s %s is not found", query, page, label)
}
