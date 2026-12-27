package metrics

import (
	"path"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "apps.installed", On: EveryAnd(10*time.Second, drawnIcons, ".local/share/applications/"), Key: "id",
		Columns: []Column{
			TextColumn("id"), TextColumn("name"), TextColumn("comment"), TextColumn("source"), TextColumn("icon"), FlagColumn("at_login"),
			// What a shortcut runs to open it, as Omarchy's own launcher does.
			TextColumn("command"), TextColumn("uninstalls").Optional(),
		},
		Read: installedApps, Within: previewing + previewWithin,
	})
	Offer(Action{Name: "apps.open", Takes: []Column{TextColumn("id")}, Run: func(h *Host, a Args) (string, error) {
		if err := desktopID(a.Text("id")); err != nil {
			return "", err
		}
		return "", h.Launch("gtk-launch", a.Text("id"))
	}})
}

func installedApps(h *Host) ([]Row, error) {
	atLogin, err := startsAtLogin(h)
	if err != nil {
		return nil, err
	}
	icons := newIcons(h)
	seen := map[string]bool{}
	var rows []Row
	for _, folder := range appFolders(h) {
		ids, err := launchers(h, folder.path)
		if err != nil {
			return nil, err
		}
		for _, id := range ids {
			if seen[id] {
				continue
			}
			seen[id] = true
			file := id + ".desktop"
			e, err := readEntry(h, path.Join(folder.path, file))
			if err != nil || e.yes("NoDisplay") || e.yes("Hidden") || e["Type"] != "Application" || e["Name"] == "" || !e.starts(h) {
				continue
			}
			row := Row{"id": id, "name": e["Name"], "comment": e["Comment"], "source": folder.from, "icon": icons.of(e["Icon"]), "at_login": atLogin(file), "command": "uwsm-app -- gtk-launch -- " + shellWord(file)}
			say(row, "uninstalls", e.uninstalls(h, folder.path, id))
			rows = append(rows, row)
		}
	}
	sortRows(rows, "name", "id")
	return rows, nil
}
