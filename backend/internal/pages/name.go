package pages

import (
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Name is what the pages call something, and the page that has it: a width alone could be anything's.
type Name struct {
	// Page is empty when the name says as much, or no page has it.
	Page string
	Name string
}

func (n Name) String() string {
	if n.Page == "" {
		return n.Name
	}
	return Label(n.Page) + ": " + n.Name
}

// NameOf is what the pages call the setting, the reading or the action with this name, or else that in words.
func NameOf(name string) Name {
	if n, ok := changed(name); ok {
		return n
	}
	if n, ok := shownAs(name); ok {
		return n
	}
	return Name{"", words.Titled(strings.ReplaceAll(name, ".", " "))}
}

// changed is what the pages call a setting or an action.
func changed(name string) (Name, bool) {
	if d, ok := deedOf(name); ok {
		return Name{d.page, d.what}, true
	}
	for _, page := range All {
		if page.Slug == "home" {
			continue
		}
		for item := range page.items {
			if label, ok := item.changes(name); ok {
				return Name{page.Slug, label}, true
			}
		}
	}
	return Name{}, false
}

// changes is what an item calls the setting or the action with this name, if it changes that.
func (i Item) changes(name string) (label string, ok bool) {
	switch i.kind {
	case view.Setting, view.Reading:
		if i.metric() == name {
			return i.label, true
		}
	case view.Drawing:
		chosen := chooses[i.drawing]
		return chosen.label, chosen.metric == name
	}
	all := i.buttons()
	if at := slices.IndexFunc(all, func(b *button) bool { return b.action == name }); at >= 0 {
		return all[at].label, true
	}
	return "", false
}

// shownAs is what the pages call something that they only show: its chart, or else the section that it is in.
func shownAs(metric string) (Name, bool) {
	for item := range monitorPage.items {
		if item.kind == view.Chart && item.metric() == metric {
			return Name{monitorPage.Slug, item.label}, true
		}
	}
	place, title, ok := home(metric)
	// A section may be called like its page.
	if title == Label(place.Page) {
		place.Page = ""
	}
	return Name{place.Page, title}, ok
}
