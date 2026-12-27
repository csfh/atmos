package search

import (
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
)

// found is a page, or a setting, or a thing of this machine, that a search found.
type found struct {
	// page is the slug of the page it is on.
	page string
	// key is the key of the setting or row on the page, if it is one, and hasKey says so. Otherwise it is the page itself.
	key    string
	hasKey bool
	// label is what the page or the setting is called.
	label string
	// section is the title of its section, if it has one.
	section string
	// isThing is whether it is a thing of this machine, which has a name of its own, and thing says which.
	isThing bool
	thing   thing
}

// thing is something of this machine that has a name, such as a device or an app. Its place is the key of its row, on
// the page of the list that it is in.
type thing struct {
	place string
	name  string
	// look is what it is known by beside its name: "page", "app", "theme", "keys" or "all". Of is the file of an app's
	// icon, the slug of a theme, or the keys of a shortcut in words.
	look   string
	of     string
	colors view.Colors
}

// pageFound is the page itself, which is what a search finds when a page is called what is asked for.
func pageFound(slug, label string) found {
	return found{page: slug, label: label}
}

// name is what the found thing is called: its own name, or else the label of the page or setting.
func (f found) name() string {
	if f.isThing {
		return f.thing.name
	}
	return f.label
}

// isPage is whether it is a page and not a setting or a thing on one.
func (f found) isPage() bool { return !f.hasKey }

// isService is whether it is a service of this machine, by its name.
func (f found) isService() bool { return f.isThing && f.page == "services" }

// isShortcut is whether it is a shortcut of this machine, by its name.
func (f found) isShortcut() bool { return f.isThing && f.page == "keybindings" }

// isAll is whether it leads to all that its list finds, not to one thing.
func (f found) isAll() bool { return f.isThing && f.thing.look == "all" }

// kind is what the window calls it: "page", "setting", "thing", "service" or "shortcut".
func (f found) kind() string {
	switch {
	case f.isPage():
		return "page"
	case f.isService():
		return "service"
	case f.isShortcut():
		return "shortcut"
	case f.isThing:
		return "thing"
	}
	return "setting"
}

// item is the item of the page with this key, as the page shows it: a setting, a list, a chart, a button or a drawing.
func item(page, key string) (pages.Item, bool) {
	for _, p := range pages.All {
		if p.Slug != page {
			continue
		}
		for _, section := range p.Sections {
			for _, it := range section.Items {
				if placeKey(it) == key {
					return it, true
				}
			}
		}
	}
	return pages.Item{}, false
}

// pageLabel is the label of the page with this slug.
func pageLabel(slug string) string {
	for _, p := range pages.All {
		if p.Slug == slug {
			return p.Label
		}
	}
	return ""
}

// hintOf is what stands below the name of the setting or button with this key on its page, or nothing.
func hintOf(page, key string) string {
	it, ok := item(page, key)
	if !ok {
		return ""
	}
	switch it.Kind() {
	case view.Setting, view.Reading, view.Press:
		return it.Hint()
	}
	return ""
}
