package pages

import (
	"slices"

	"github.com/csfh/atmos/backend/internal/view"
)

// sumsUp are the pages that show again what is at home on another.
var sumsUp = []string{"monitor", "diagnostics", "sentinel", "home", "favorites"}

// home is where a metric is at home: not on a page that sums up others, unless it is only there. Where it has a row of
// its own comes before a drawing that is made of it, such as the preview of the desktop. The title is that of the
// section.
func home(metric string) (place view.Place, title string, ok bool) {
	for _, own := range []bool{true, false} {
		for _, summing := range []bool{false, true} {
			for _, page := range All {
				if slices.Contains(sumsUp, page.Slug) != summing {
					continue
				}
				if key, title, ok := page.shows(metric, own); ok {
					return view.Place{Page: page.Slug, Key: key}, title, true
				}
			}
		}
	}
	return view.Place{}, "", false
}

// shows is the key of the first item that shows a metric, and the title of its section. With own only one counts that
// is about it, and doesn't just need it.
func (p Page) shows(metric string, own bool) (key, title string, ok bool) {
	for _, section := range p.Sections {
		for _, item := range section.Items {
			if !slices.Contains(item.metrics, metric) || own && !item.isOf(metric) {
				continue
			}
			// What is drawn has places of its own.
			if chosen, ok := chooses[item.drawing]; ok {
				return chosen.place, section.Title, true
			}
			return item.key(), section.Title, true
		}
	}
	return "", "", false
}

func (i Item) isOf(metric string) bool {
	switch i.kind {
	case view.Drawing:
		return chooses[i.drawing].metric == metric
	case view.List: // it may only take its names from another
		return i.metrics[0] == metric
	}
	return true
}

// Label is the title of the page with this slug.
func Label(slug string) string {
	page, _ := Named(slug)
	return page.Label
}
