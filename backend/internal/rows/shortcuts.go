package rows

import (
	"cmp"
	"slices"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// shortcutGroups are what the shortcuts are about, in the order of their list. Those added here come first, and those
// with keys that already show what they do last.
var shortcutGroups = []struct{ name, title string }{
	{"added", "Added shortcuts"}, {"clipboard", "Clipboard"}, {"windows", "Windows"},
	{"window_sizes", "Window sizes"}, {"window_groups", "Window groups"}, {"workspaces", "Workspaces"},
	{"displays", "Displays"}, {"tools", "Menus and tools"}, {"notifications", "Notifications and reminders"},
	{"capture", "Screenshots and recordings"}, {"language", "Input language"}, {"dictation", "Dictation"},
	{"apps", "Apps"}, {"other", "Other shortcuts"}, {"special", "Special keys"},
}

// shortcutGroup is the place of a shortcut among shortcutGroups.
func shortcutGroup(r metric.Row) int {
	_, added := r["command"].(string)
	special := mediaKey(lastKey(r.Text("keys"))) != "" || r.Text("group") == "media"
	about := r.Text("group")
	switch {
	case added:
		about = "added"
	case special:
		about = "special"
	case about == "":
		about = "other"
	}
	at := slices.IndexFunc(shortcutGroups, func(g struct{ name, title string }) bool { return g.name == about })
	if at < 0 {
		at = slices.IndexFunc(shortcutGroups, func(g struct{ name, title string }) bool { return g.name == "other" })
	}
	return max(at, 0)
}

// Shortcuts are what the desktop does for its keys. Those added here come first, and each group has a heading. Two
// shortcuts for the same are in one row.
func Shortcuts(m machine.Machine) []view.Entry {
	all := tellOnce(m.Rows("keys.shortcuts"))
	slices.SortStableFunc(all, func(a, b metric.Row) int { return cmp.Compare(shortcutGroup(a), shortcutGroup(b)) })
	var rows []view.Entry
	shared := sharing{}
	// Where each group begins, of those that have a row of their own.
	var begins []struct{ of, at int }
	for _, r := range all {
		row := shortcutEntry(r)
		if shared.join(rows, row) {
			continue
		}
		of := shortcutGroup(r)
		if len(begins) == 0 || begins[len(begins)-1].of != of {
			begins = append(begins, struct{ of, at int }{of, len(rows)})
		}
		rows = append(rows, row)
	}
	gather(rows)
	var groups []group
	for _, b := range begins {
		groups = append(groups, group{b.at, shortcutGroups[b.of].name, shortcutGroups[b.of].title})
	}
	head(rows, groups)
	return rows
}

func shortcutEntry(r metric.Row) view.Entry {
	raw := r.Text("keys")
	e := view.Entry{Key: r.Text("id"), Title: r.Text("does"), Keys: []string{shownKeys(raw)}}
	if command, ok := r["command"].(string); ok {
		return addedShortcut(e, raw, r.Text("does"), command)
	}
	if also, _ := r["also"].([]string); len(also) > 0 {
		e.Detail = view.Details("Also: " + strings.Join(also, ", "))
	}
	return e
}

// shownKeys is the keys of a shortcut as they are printed. A key such as the right Alt is held itself as it is let go,
// so it is not repeated.
func shownKeys(keys string) string {
	last := lastKey(keys)
	itself := keyName(last)
	for _, prefix := range []string{"Left ", "Right "} {
		for strings.HasPrefix(itself, prefix) {
			itself = strings.TrimPrefix(itself, prefix)
		}
	}
	sided := itself != keyName(last)
	var shown []string
	for key := range strings.SplitSeq(keys, " + ") {
		if sided && key == itself {
			continue
		}
		shown = append(shown, keyName(key))
	}
	return strings.Join(shown, " + ")
}

// addedShortcut is a shortcut that was added here, which can be changed or removed.
func addedShortcut(e view.Entry, keys, name, command string) view.Entry {
	change := asked("Change", "", view.Run("keys.change_shortcut",
		view.Args{"was": keys, "keys": keys, "name": name, "command": command}, keys),
		view.Field{Name: "keys", Label: "Keys"}, view.Field{Name: "name", Label: "Name"},
		view.Field{Name: "command", Label: "Command", Long: true})
	change.Asks.Of = "the shortcut for"
	remove := confirmed("Remove", "The keys then do nothing until you add a shortcut for them again.",
		view.Run("keys.remove_shortcut", view.Args{"keys": keys}, keys), "the shortcut for")
	e.Detail = view.Details(command)
	e.Code = command
	e.Buttons = []view.Button{change}
	e.Asides = []view.Button{remove}
	return e
}
