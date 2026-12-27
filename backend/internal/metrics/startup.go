package metrics

import (
	"cmp"
	"fmt"
	"path"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "apps.startup", On: EveryAnd(5*time.Second, drawnIcons, ".config/autostart/"), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("name"), TextColumn("command"), TextColumn("icon"), FlagColumn("on"), TextColumn("comment").Optional()},
		Read:    startupApps, Within: previewing + previewWithin,
	})
	Offer(Action{Name: "apps.set_startup", Takes: []Column{TextColumn("id"), FlagColumn("on")}, Table: "apps.startup", Run: setStartup,
		Changes: func(h *Host, a Args) (Effect, error) {
			starting, err := startupApps(h)
			all, _ := installedApps(h) // for its name
			on := rowOf(starting, "id", a.Text("id")).Flag("on")
			return turned("apps.set_startup", called(append(starting, all...), "id", a.Text("id")), on, err == nil, a), nil
		}})
}

const ownAutostart = ".config/autostart"

// A login starts what has a desktop entry in one of these. The user's goes before the system's.
const (
	systemAutostart = "/etc/xdg/autostart"
)

// startsAtLogin tells whether a login starts what has this file. See startupApps.
func startsAtLogin(h *Host) (func(file string) bool, error) {
	dirs := []string{h.Home(ownAutostart), systemAutostart}
	var files [2][]string
	for i, dir := range dirs {
		var err error
		if files[i], err = h.List(dir); err != nil {
			return nil, err
		}
	}
	return func(file string) bool {
		for i, dir := range dirs {
			if slices.Contains(files[i], file) {
				e, err := readEntry(h, path.Join(dir, file))
				return err == nil && !e.yes("Hidden") && forHyprland(e)
			}
		}
		return false
	}, nil
}

// startupApps lists what a login starts from autostart folders. A user's file goes before the system's of the same
// name, and Hidden=true turns it off.
func startupApps(h *Host) ([]Row, error) {
	icons := newIcons(h)
	by := map[string]Row{}
	for _, dir := range []string{systemAutostart, h.Home(ownAutostart)} {
		ids, err := launchers(h, dir)
		if err != nil {
			return nil, err
		}
		for _, id := range ids {
			e, err := readEntry(h, path.Join(dir, id+".desktop"))
			if err != nil || !forHyprland(e) {
				continue
			}
			// A user's file that only turns the system's off says nothing of its own.
			if !e.starts(h) || by[id] == nil && e["Exec"] == "" {
				delete(by, id)
				continue
			}
			row := Row{"id": id, "name": cmp.Or(e["Name"], id), "command": e["Exec"], "icon": icons.of(e["Icon"]), "on": !e.yes("Hidden")}
			if e["Comment"] != "" {
				row["comment"] = e["Comment"]
			}
			if had := by[id]; had != nil && e["Name"] == "" {
				had["on"] = row["on"]
				row = had
			}
			by[id] = row
		}
	}
	var rows []Row
	for _, row := range by {
		rows = append(rows, row)
	}
	sortRows(rows, "name", "id")
	return rows, nil
}

func forHyprland(e entry) bool {
	names := func(key string) []string { return strings.Split(strings.Trim(e[key], ";"), ";") }
	if e["OnlyShowIn"] != "" {
		return slices.Contains(names("OnlyShowIn"), "Hyprland")
	}
	return !slices.Contains(names("NotShowIn"), "Hyprland")
}

func setStartup(h *Host, a Args) (string, error) {
	id, on := a.Text("id"), a.Flag("on")
	if err := desktopID(id); err != nil {
		return "", err
	}
	file := id + ".desktop"
	mine, system := h.Home(path.Join(ownAutostart, file)), path.Join(systemAutostart, file)
	return "", h.Edit(mine, func(text string) (string, error) {
		if on {
			return startingEntry(h, id, text, h.Exists(system))
		}
		return idleEntry(text, h.Exists(system)), nil
	})
}

// startingEntry is the user's own file for an app that opens at login. text is what is in it now, and system whether the
// system has one, which counts where the user has none.
func startingEntry(h *Host, id, text string, system bool) (string, error) {
	switch {
	case system && (text == "" || strings.Contains(text, madeByAtmos)):
		return "", nil
	case text != "":
		return withoutHidden(text), nil
	}
	for _, folder := range appFolders(h) {
		if app, err := h.File(path.Join(folder.path, id+".desktop")); err == nil {
			return headed(string(app), madeByAtmos), nil
		}
	}
	return "", fmt.Errorf("there is no app called %s", id)
}

// idleEntry is that file for one that doesn't.
func idleEntry(text string, system bool) string {
	switch {
	case !system && (text == "" || strings.Contains(text, madeByAtmos)):
		return ""
	case text != "":
		return headed(withoutHidden(text), "Hidden=true")
	}
	return entryHead + madeByAtmos + "\nHidden=true\n"
}
