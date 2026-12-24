package metrics

import (
	"encoding/json"
	"fmt"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{Name: "dock.pinned", On: configFile, Key: "id", Columns: []Column{TextColumn("id")}, Read: func(h *Host) ([]Row, error) {
		if !h.Has(dock) {
			return nil, Absent("this version of Omarchy doesn't have a dock")
		}
		ids, err := pinned(h)
		var rows []Row
		for _, id := range ids {
			rows = append(rows, Row{"id": id})
		}
		return rows, err
	}})
	// Where it was among the others is for taking back that it was removed.
	Offer(Action{Name: "dock.pin", Queue: dock, Takes: []Column{TextColumn("id"), NumberColumn("at", Count).Optional()}, Logs: appName, Run: func(h *Host, a Args) (string, error) {
		id := a.Text("id")
		if err := desktopID(id); err != nil {
			return "", err
		}
		if _, given := a["at"]; !given {
			return "", h.Run(dock, "pin", id)
		}
		ids, err := pinned(h)
		if err != nil {
			return "", err
		}
		return "", pinAt(h, ids, id, a.Number("at"))
	}})
	Offer(Action{Name: "dock.move", Queue: dock, Takes: []Column{TextColumn("id"), NumberColumn("at", Count)}, Logs: appName, Run: func(h *Host, a Args) (string, error) {
		id := a.Text("id")
		ids, err := pinned(h)
		if err != nil {
			return "", err
		}
		if !slices.Contains(ids, id) {
			return "", fmt.Errorf("%s is not in the dock any more", id)
		}
		return "", pinAt(h, ids, id, a.Number("at"))
	}})
	Offer(Action{Name: "dock.unpin", Queue: dock, Takes: []Column{TextColumn("id")}, Logs: appName, Run: func(h *Host, a Args) (string, error) {
		if err := desktopID(a.Text("id")); err != nil {
			return "", err
		}
		return "", h.Run(dock, "unpin", a.Text("id"))
	}})
}

// pinAt gives an app this place among the others.
func pinAt(h *Host, ids []string, id string, at float64) error {
	ids = slices.DeleteFunc(ids, func(other string) bool { return other == id })
	place := min(max(int(at), 0), len(ids))
	return h.Run(dock, append([]string{"pinned"}, slices.Insert(ids, place, id)...)...)
}

func appName(h *Host, a Args) string {
	all, _ := installedApps(h)
	return called(all, "id", a.Text("id"))
}

// pinned returns the ids of the apps in the dock, in its order. Omarchy has some for who never chose any.
func pinned(h *Host) ([]string, error) {
	for _, file := range []string{h.Home(shellConfig), shellDefaults} {
		text, err := h.Text(file)
		if err != nil {
			return nil, err
		}
		if strings.TrimSpace(text) == "" {
			continue
		}
		var all struct{ Dock struct{ Pinned []string } }
		if err := json.Unmarshal([]byte(text), &all); err != nil {
			return nil, fmt.Errorf("%s: %w", file, err)
		}
		if all.Dock.Pinned == nil {
			continue
		}
		var ids []string
		for _, id := range all.Dock.Pinned {
			if id = strings.TrimSuffix(strings.TrimSpace(id), ".desktop"); id != "" && !slices.Contains(ids, id) {
				ids = append(ids, id)
			}
		}
		return ids, nil
	}
	return nil, nil
}
