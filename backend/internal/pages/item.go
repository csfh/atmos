package pages

import (
	"github.com/csfh/atmos/backend/internal/view"
)

// Item is one thing on a page. It is made with one of the functions below, and never otherwise.
type Item struct {
	kind  view.Kind
	label string
	hint  string
	// metrics are what it shows. The first is what a setting or a chart is of, or the table of a list.
	metrics []string
	drawing drawing
	// page is where a link leads.
	page string
	// run is the button of a button, and offers are those beside a reading.
	run    *button
	offers []offer
	list   *list_
}

// set is a setting, or a reading when atmosd can't change it.
func set(metric, label, hint string) Item {
	return Item{kind: view.Setting, metrics: []string{metric}, label: label, hint: hint}
}

// with is a reading with the buttons that change it, each there while it would do something.
func with(metric, label, hint string, offers ...offer) Item {
	return Item{kind: view.Reading, metrics: []string{metric}, label: label, hint: hint, offers: offers}
}

// link opens another page.
func link(page string) Item { return Item{kind: view.Link, page: page} }

// note is a sentence between the others.
func note(text string) Item { return Item{kind: view.Note, label: text} }

// chart is how a metric went over time.
func chart(metric, label string) Item {
	return Item{kind: view.Chart, metrics: []string{metric}, label: label}
}

// draw is something with a drawing of its own, and the metrics it shows.
func draw(what drawing, metrics ...string) Item {
	return Item{kind: view.Drawing, drawing: what, metrics: metrics}
}

// own is the list of the shortcuts that a window has itself, which nobody but it knows.
func own() Item { return Item{kind: view.Own} }

// metric is what a setting or a chart is of, or the table of a list. It is empty for all else.
func (i Item) metric() string {
	if len(i.metrics) == 0 || i.kind == view.Drawing {
		return ""
	}
	return i.metrics[0]
}

// buttons are all that it can have.
func (i Item) buttons() []*button {
	if i.run != nil {
		return []*button{i.run}
	}
	var all []*button
	for _, offer := range i.offers {
		all = append(all, offer.button)
	}
	return all
}

// Kind is what the item is: a setting, a reading, a button, a list, and so on.
func (i Item) Kind() view.Kind { return i.kind }

// Label is what the item is called, and Hint what it is for, as the page says it.
func (i Item) Label() string { return i.label }
func (i Item) Hint() string  { return i.hint }

// Metrics are what the item shows. The first is what a setting or a chart is of, or the table of a list.
func (i Item) Metrics() []string { return i.metrics }

// ButtonLabels are what the buttons of the item are called, whether or not they are there now.
func (i Item) ButtonLabels() []string {
	var labels []string
	for _, b := range i.buttons() {
		labels = append(labels, b.label)
	}
	return labels
}
