package pages

import (
	"github.com/csfh/atmos/backend/internal/charts"
	"github.com/csfh/atmos/backend/internal/drawings"
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
)

// Show is a page on this machine.
func (p Page) Show(m machine.Machine) view.Page {
	out := view.Page{Slug: p.Slug}
	for _, section := range p.Sections {
		out.Sections = append(out.Sections, view.Section{Title: section.Title, Items: section.show(m)})
	}
	return out
}

func (s Section) show(m machine.Machine) []view.Item {
	lines := s.missing(m)
	items := []view.Item{}
	for _, item := range s.Items {
		if line := lines[item.metric()]; line != nil && item.kind == view.Setting {
			// One line says so for all of them, where the first would be.
			if line.For[0] == item.key() {
				items = append(items, *line)
			}
			continue
		}
		if !item.leftOut(m) {
			items = append(items, item.show(m))
		}
	}
	return items
}

func (i Item) show(m machine.Machine) view.Item {
	out := view.Item{Kind: i.kind, Key: i.key(), Label: i.label, Hint: i.hint}
	switch i.kind {
	case view.Setting:
		i.showSetting(m, &out)
	case view.Reading:
		i.showReading(m, &out)
	case view.Press:
		i.showButton(m, &out)
	case view.List:
		i.showList(m, &out)
	case view.Link:
		page, _ := Named(i.page)
		out.Label, out.Hint, out.Leads = page.Label, page.About, &view.Place{Page: page.Slug}
	case view.Chart:
		out.Metric, out.Hint, out.Of = i.metric(), charts.Fully(m, i.metric()), charts.Now(m, i.metric())
	case view.Drawing:
		out.Drawing = string(i.drawing)
		if of := draws[i.drawing]; of != nil {
			out.Of = of(m)
			out.Reading = drawings.Waits(out.Of)
		}
	}
	return out
}
