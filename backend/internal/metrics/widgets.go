package metrics

import (
	"fmt"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const (
	pluginCatalog = "omarchy-plugin-catalog"
	// widgetsFile holds where on the bar the widgets were that Atmos turned off, and their settings: the shell
	// forgets both.
	widgetsFile = ".local/state/atmos/widgets.json"
)

func init() {
	Register(Table{
		Name: "bar.widgets", On: Files(polled, shellConfig, ".config/omarchy/plugins/"), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("name"), TextColumn("about"), TextColumn("replaces"), FlagColumn("on"), TextColumn("section"), NumberColumn("at", Count), FlagColumn("own")},
		Read:    widgets,
	})
	Offer(Action{Name: "bar.set_widget", Queue: "bar widgets", Takes: []Column{TextColumn("id"), FlagColumn("on")}, Table: "bar.widgets",
		Changes: flips("bar.set_widget", "id", "on", widgets), Run: setWidget})
}

func widgets(h *Host) ([]Row, error) {
	all, err := barPlugins(h)
	if err != nil {
		return nil, err
	}
	there, err := onBar(h)
	if err != nil {
		return nil, err
	}
	on := func(id string) bool { return slices.ContainsFunc(there, func(w placed) bool { return w.ID == id }) }
	var rows []Row
	for _, p := range all {
		// The shell has either a widget or somebody's own copy of it. While that is on the bar, it stands for both.
		if slices.ContainsFunc(all, func(own plugin) bool { return own.clonedFrom == p.ID && on(own.ID) }) {
			continue
		}
		replaces := ""
		if p.clonedFrom != "" {
			replaces = p.clonedFrom
			if i := slices.IndexFunc(all, func(of plugin) bool { return of.ID == p.clonedFrom }); i >= 0 {
				replaces = all[i].Name
			}
		}
		about := p.BarWidget.Description
		if about == "" {
			about = p.Description
		}
		// One that is off is nowhere.
		var is placed
		if i := slices.IndexFunc(there, func(w placed) bool { return w.ID == p.ID }); i >= 0 {
			is = there[i]
		}
		rows = append(rows, Row{"id": p.ID, "name": p.Name, "about": about, "replaces": replaces, "on": on(p.ID), "section": is.Section, "at": float64(is.Index), "own": p.isOwn(h)})
	}
	slices.SortFunc(rows, func(a, b Row) int {
		if d := strings.Compare(strings.ToLower(a.Text("name")), strings.ToLower(b.Text("name"))); d != 0 {
			return d
		}
		return strings.Compare(a.Text("id"), b.Text("id"))
	})
	return rows, nil
}

// setWidget turns a widget on or off. The shell drops the place and the settings of one that is turned off, so they
// are kept here until it is turned on again.
func setWidget(h *Host, a Args) (string, error) {
	id, on := a.Text("id"), a.Flag("on")
	all, err := barPlugins(h)
	if err != nil {
		return "", err
	}
	known := slices.IndexFunc(all, func(p plugin) bool { return p.ID == id })
	if known < 0 || strings.HasPrefix(id, "-") {
		return "", fmt.Errorf("there is no widget %s", id)
	}
	there, err := onBar(h)
	if err != nil {
		return "", err
	}
	at := slices.IndexFunc(there, func(w placed) bool { return w.ID == id })
	if on == (at >= 0) {
		return "", nil
	}
	if !on {
		// With a copy gone, the shell has what it was made from in its place, with its settings.
		if all[known].clonedFrom == "" {
			if err := editGone(h, func(gone map[string]placed) { gone[id] = there[at] }); err != nil {
				return "", err
			}
		}
		return "", h.Run("omarchy-plugin-disable", id)
	}
	// One that takes the place of its original, or of its copy, gets the settings of that from the shell.
	stands := slices.ContainsFunc(there, func(w placed) bool {
		return w.ID == all[known].clonedFrom || slices.ContainsFunc(all, func(p plugin) bool { return p.ID == w.ID && p.clonedFrom == id })
	})
	if stands {
		return "", h.Run("omarchy-plugin-enable", id)
	}
	return "", putBack(h, id)
}
