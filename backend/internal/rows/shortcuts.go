package rows

import (
	"cmp"
	"fmt"
	"slices"
	"strconv"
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

// Shortcuts are what the desktop does for its keys. Those added here come first, and each group has a heading.
func Shortcuts(m machine.Machine) []view.Entry {
	all := tellOnce(m.Rows("keys.shortcuts"))
	slices.SortStableFunc(all, func(a, b metric.Row) int { return cmp.Compare(shortcutGroup(a), shortcutGroup(b)) })
	var rows []view.Entry
	// Where each group begins, of those that have a row of their own.
	var begins []struct{ of, at int }
	for _, r := range all {
		of := shortcutGroup(r)
		if len(begins) == 0 || begins[len(begins)-1].of != of {
			begins = append(begins, struct{ of, at int }{of, len(rows)})
		}
		rows = append(rows, shortcutEntry(r))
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

// tellOnce leaves one row for keys that do several things at once, each of which says what the others do. It is the
// one that was added here, or else the one that tells the most: what other keys do, too, is told apart by the others.
func tellOnce(all []metric.Row) []metric.Row {
	type rank struct {
		row   string
		order []int
	}
	best := map[string]rank{}
	for _, r := range all {
		also, _ := r["also"].([]string)
		if len(also) == 0 {
			continue
		}
		asOften := 0
		for _, other := range all {
			if other.Text("does") == r.Text("does") {
				asOften++
			}
		}
		order := []int{boolInt(!hasText(r, "command")), boolInt(!hasText(r, "group")), asOften}
		key := together(r)
		if had, ok := best[key]; !ok || slices.Compare(order, had.order) < 0 {
			best[key] = rank{r.Text("id"), order}
		}
	}
	var out []metric.Row
	for _, r := range all {
		if also, _ := r["also"].([]string); len(also) == 0 || best[together(r)].row == r.Text("id") {
			out = append(out, r)
		}
	}
	return out
}

// together is the keys of a shortcut with all that it does, so that those that do the same are found.
func together(r metric.Row) string {
	also, _ := r["also"].([]string)
	does := append(slices.Clone(also), r.Text("does"))
	slices.Sort(does)
	return r.Text("keys") + "\x00" + strings.Join(does, "\x00")
}

// hasText is whether a row has a column with text in it.
func hasText(r metric.Row, column string) bool {
	_, ok := r[column].(string)
	return ok
}

// gather finds the shortcuts that do the same for each of the numbers from 1, with the key of that number: "Switch to
// workspace 1" to "Switch to workspace 10" say no more than one row with all of these keys.
func gather(rows []view.Entry) {
	// Fewer are read as quickly one by one.
	const few = 3
	for _, s := range numbered(rows) {
		if len(s.at) < few {
			continue
		}
		last := len(s.at)
		title := fmt.Sprintf("%s 1–%d", s.what, last)
		row := view.Entry{
			Key: s.held + " " + title, Title: title,
			Keys: []string{fmt.Sprintf("%s + 1–%d", s.held, last%10)},
		}
		for _, i := range s.at {
			rows[i].Later = true
			if strings.HasSuffix(rows[i].Title, " 1") {
				rows[i].For, rows[i].Later = &row, false
			}
		}
	}
}

// series are the rows that do the same for each of the numbers from 1, by the rows at those places.
type series struct {
	what, held string
	at         []int
}

// numbered finds the series of rows, which go on from 1 in order, each with the key of its number.
func numbered(rows []view.Entry) []series {
	var all []series
	for i, row := range rows {
		if len(row.Keys) != 1 || row.Detail.String() != "" {
			continue
		}
		at := strings.LastIndex(row.Title, " ")
		cut := strings.LastIndex(row.Keys[0], " + ")
		if at < 0 || cut < 0 {
			continue
		}
		what, number := row.Title[:at], row.Title[at+1:]
		held, key := row.Keys[0][:cut], row.Keys[0][cut+3:]
		n := 1
		found := slices.IndexFunc(all, func(s series) bool { return s.what == what && s.held == held })
		if found >= 0 {
			n = len(all[found].at) + 1
		}
		// The key for 10 is 0.
		if number != strconv.Itoa(n) || key != strconv.Itoa(n%10) || n > 10 {
			continue
		}
		if found >= 0 {
			all[found].at = append(all[found].at, i)
		} else {
			all = append(all, series{what, held, []int{i}})
		}
	}
	return all
}
