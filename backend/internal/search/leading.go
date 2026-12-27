package search

import (
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
)

// leadsTo is where a found thing is, on its page.
func leadsTo(m machine.Machine, f found, query string) view.Place {
	if f.isPage() {
		return view.Place{Page: f.page}
	}
	out := view.Place{Page: f.page, Key: f.key}
	if f.isThing {
		out.Entry = f.thing.row
	}
	if f.isAll() {
		out.Find = query
	}
	if list, setting, ok := settingOfRows(m, f.key); ok {
		out.Key, out.Setting = list, setting
	}
	return out
}

// settingOfRows is the list and the label of a setting that each row of it has, by the key that the setting is found by.
func settingOfRows(m machine.Machine, key string) (list, setting string, ok bool) {
	if table, label, apart := pages.Apart(m, key); apart {
		return table, label, true
	}
	const displays = "displays.connected"
	list = "list " + displays
	setting, of := strings.CutPrefix(key, list+" ")
	return list, setting, of && slices.Contains(inRows([]string{displays}), setting)
}
