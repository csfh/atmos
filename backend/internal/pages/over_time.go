package pages

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/view"
)

// Charts are the metrics that a page has charts of.
func (p Page) Charts() []string {
	var all []string
	for item := range p.items {
		if item.kind == view.Chart {
			all = append(all, item.metric())
		}
	}
	return all
}

// Recent are the metrics of which a page draws the last minutes.
func (p Page) Recent() []string {
	for item := range p.items {
		if slices.Contains([]drawing{overview, vitals}, item.drawing) {
			return []string{"cpu.usage"}
		}
	}
	return nil
}
