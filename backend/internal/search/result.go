package search

import (
	"fmt"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
)

// result is a found thing as the window draws it: what it is called, what it is, and where it leads.
func result(m machine.Machine, f found, query string) view.Result {
	r := view.Result{Label: f.name(), Kind: f.kind(), Group: groupOf(f.kind()), Page: f.page, Section: f.section}
	r.At, r.Place, r.All = whereIs(f), leadsTo(m, f, query), f.isAll()
	switch {
	case f.isAll():
		// It is of none in particular.
	case f.isThing && f.thing.look == "app":
		r.Mark = view.App(f.thing.of)
	case f.isThing && f.thing.look == "theme":
		r.Mark = &view.Mark{Kind: "theme", Of: f.thing.of}
	default:
		r.Mark = view.OnPage(f.page)
	}
	if f.isThing && f.thing.look == "keys" {
		r.Keys = keysSaid(f)
	}
	r.Colors = themeColors(f)
	r.Why = whyFound(f, query)
	r.Missing = missingHere(m, f)
	r.Buttons = buttonsOf(m, f)
	return r
}

// whereIs is the page of a found thing and its section, as a page may be called the same as what is on it.
func whereIs(f found) string {
	page := pageLabel(f.page)
	switch {
	case f.section == "" || f.section == f.name() || f.section == page:
		return page
	case f.isService():
		return f.section // they are in a group that is called like the page
	}
	return page + " / " + f.section
}

// groupOf is the heading that results of a kind are listed under.
func groupOf(kind string) string {
	return map[string]string{
		"page": "Pages", "setting": "Settings", "thing": "On this machine", "shortcut": "Keyboard shortcuts", "service": "Services",
	}[kind]
}

// counted is how much was found.
func counted(count int) string {
	if count == 1 {
		return "1 result"
	}
	return fmt.Sprintf("%d results", count)
}

// keysSaid are the keys of a shortcut, as they are said beside its name.
func keysSaid(f found) string {
	keys := f.thing.of
	// By itself it could be anything: that of "Volume up" is called the same.
	if !strings.Contains(keys, " + ") && !strings.Contains(keys, " or ") {
		keys += " key"
	}
	if home, ok := inWindow(); ok && home.key == f.key {
		keys += " in Atmos"
	}
	return keys
}

// themeColors are the colors of a theme that a result is drawn in, as its card is. Nothing else has them.
func themeColors(f found) *view.Colors {
	if !f.isThing || f.thing.look != "theme" {
		return nil
	}
	colors := f.thing.colors
	return &colors
}

// whyFound is why a page or a setting was found when its name doesn't say so. Things are found by their names.
func whyFound(f found, query string) *view.Why {
	switch {
	case f.isThing:
		return nil
	case f.isPage():
		return toldBy(f.page, query)
	}
	return foundIn(f, query)
}

// buttonsOf is what can be done with a setting or a button now, as the window offers it.
func buttonsOf(m machine.Machine, f found) []view.Button {
	if !f.hasKey || f.isThing {
		return nil
	}
	it, ok := item(f.page, f.key)
	if !ok {
		return nil
	}
	return it.Buttons(m)
}
