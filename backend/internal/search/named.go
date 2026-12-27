package search

import (
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/pages"
	"github.com/csfh/atmos/backend/internal/view"
)

// named is a thing of this machine, and the words of its name.
type named struct {
	found found
	// own is its name in words, and all is the same with each two in a row as one.
	own []string
	all []string
}

// names are all the things of this machine that have a name, from the rows of their tables as they are now.
func names(m machine.Machine) []named {
	var out []named
	for _, table := range append(slices.Clone(Metrics), "") {
		home, ok := homeOf(table)
		if table == "" {
			home, ok = inWindow()
		}
		if !ok {
			continue
		}
		for _, t := range namedThings(m, table, home) {
			f := home
			f.isThing, f.thing = true, t
			out = append(out, named{found: f, own: plain(t.name), all: tokens(t.name)})
		}
	}
	return out
}

// inWindow is where the shortcuts are that work in the window, which no table has.
func inWindow() (found, bool) {
	return findItem([]string{"keybindings"}, func(it pages.Item) bool {
		return it.Kind() == view.List && len(it.Metrics()) == 0
	})
}

// namedThings are what a table has names for, as things. Its home is the page and list that has its rows.
func namedThings(m machine.Machine, table string, home found) []thing {
	if table == "appearance.themes" {
		var out []thing
		for _, row := range m.Rows(table) {
			slug := row.Text("slug")
			colors := view.Colors{
				Dark: row.Flag("dark"), Accent: row.Text("accent"),
				Background: row.Text("background"), Foreground: row.Text("foreground"),
			}
			out = append(out, thing{row: "theme-" + slug, name: row.Text("name"), look: "theme", of: slug, colors: colors})
		}
		return out
	}
	it, ok := item(home.page, home.key)
	if !ok || it.Kind() != view.List {
		return nil
	}
	var out []thing
	for _, entry := range it.Entries(m) {
		out = append(out, thingOf(home, entry))
	}
	return out
}

// thingOf is a row of a list as a thing: by its app's icon when it has one, by its keys on the shortcuts page, and
// otherwise by the page.
func thingOf(home found, entry view.Entry) thing {
	t := thing{row: entry.Key, name: entry.Title, look: "page"}
	switch {
	case entry.Mark != nil && entry.Mark.Kind == "app" && entry.Mark.Of != "":
		t.look, t.of = "app", entry.Mark.Of
	case entry.Mark == nil && home.page == "keybindings":
		t.look, t.of = "keys", strings.Join(entry.Keys, " or ")
	}
	return t
}

// kindOf is what the things of a page are called, besides what the page is.
func kindOf(page string) string {
	switch page {
	case "applications":
		return "app program"
	case "agentic":
		return "agent"
	case "appearance":
		return "theme"
	case "bluetooth", "input":
		return "device"
	case "network":
		return "wi-fi vpn"
	case "disks":
		return "drive"
	case "sound":
		return "volume audio mute unmute"
	case "keybindings":
		return "shortcut"
	}
	return ""
}
