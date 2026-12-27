package metrics

import (
	"encoding/json"
	"fmt"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const noDock = "this version of Omarchy doesn't have a dock"

func init() {
	Register(Table{Name: "dock.pinned", On: configFile, Key: "id", Columns: []Column{TextColumn("id")}, Read: func(h *Host) ([]Row, error) {
		if !h.Has(dock) {
			return nil, Absent(noDock)
		}
		ids, err := pinned(h)
		var rows []Row
		for _, id := range ids {
			rows = append(rows, Row{"id": id})
		}
		return rows, err
	}})
	// The same in one text, which profiles and Omafiles can hold.
	Register(Text{
		Name: "dock.apps", On: configFile, Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			if !h.Has(dock) {
				return "", Absent(noDock)
			}
			ids, err := pinned(h)
			return strings.Join(ids, ", "), err
		},
		Check: func(text string) error {
			ids := idsIn(text)
			for i, id := range ids {
				if err := desktopID(id); err != nil {
					return err
				}
				if slices.Contains(ids[:i], id) {
					return fmt.Errorf("%s is there twice", id)
				}
			}
			return nil
		},
		Write: func(h *Host, text string) error { return pinAll(h, idsIn(text)) },
	})
	// Where it was among the others is for taking back that it was removed.
	Offer(Action{Name: "dock.pin", Queue: dock, Takes: []Column{TextColumn("id"), NumberColumn("at", Count).Optional()}, Changes: docks("pin"), Run: func(h *Host, a Args) (string, error) {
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
	Offer(Action{Name: "dock.move", Queue: dock, Takes: []Column{TextColumn("id"), NumberColumn("at", Count)}, Changes: docks("move"), Run: func(h *Host, a Args) (string, error) {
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
	Offer(Action{Name: "dock.unpin", Queue: dock, Takes: []Column{TextColumn("id")}, Changes: docks("unpin"), Run: func(h *Host, a Args) (string, error) {
		if err := desktopID(a.Text("id")); err != nil {
			return "", err
		}
		return "", h.Run(dock, "unpin", a.Text("id"))
	}})
	for name, options := range map[string][]string{
		"position": {"top", "bottom", "left", "right"}, "visibility": {"always", "first-app", "hidden", "off"}, "background": {"auto", "none", "glassy"},
	} {
		Register(Choice{
			Name: "dock." + name, Options: options, On: configFile, Keep: NoHistory,
			Read: func(h *Host) (string, error) {
				if !h.Has(dock) {
					return "", Absent(noDock)
				}
				return lineOf(h, shellConfig, dock, name)
			},
			Write: func(h *Host, value string) error { return h.Run(dock, name, value) },
		})
	}
}

// docks is what becomes of an app in the dock. Undoing that has it in its place again, or not there.
func docks(verb string) func(*Host, Args) (Effect, error) {
	return func(h *Host, a Args) (Effect, error) {
		ids, err := pinned(h)
		if err != nil {
			return Effect{}, err
		}
		id := a.Text("id")
		at := slices.Index(ids, id)
		if _, placed := a["at"]; !placed && (at >= 0) == (verb == "pin") {
			return Effect{}, nil // it is so already
		}
		all, _ := installedApps(h)
		does := Effect{Of: called(all, "id", id), Undo: Back("dock.unpin", Args{"id": id})}
		if at >= 0 {
			does.Undo = Back("dock.pin", Args{"id": id, "at": float64(at)})
		}
		return does, nil
	}
}

// pinAt gives an app this place among the others.
func pinAt(h *Host, ids []string, id string, at float64) error {
	ids = slices.DeleteFunc(ids, func(other string) bool { return other == id })
	place := min(max(int(at), 0), len(ids))
	return pinAll(h, slices.Insert(ids, place, id))
}

// pinAll has only these apps in the dock, in this order.
func pinAll(h *Host, ids []string) error {
	if len(ids) > 0 {
		return h.Run(dock, append([]string{"pinned"}, ids...)...)
	}
	// Told none, the command only prints those that are there.
	had, err := pinned(h)
	for _, id := range had {
		if err == nil {
			err = h.Run(dock, "unpin", id)
		}
	}
	return err
}

func idsIn(text string) []string {
	if text == "" {
		return nil
	}
	return strings.Split(text, ", ")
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

const dock = "omarchy-dock"
