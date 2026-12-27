package metrics

import (
	"encoding/json"
	"fmt"
	"maps"
	"slices"
	"strconv"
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

// placed is a widget on the bar: its part of the bar, its place there, and its own settings.
type placed struct {
	ID       string                     `json:"-"`
	Section  string                     `json:"section"`
	Index    int                        `json:"index"`
	Settings map[string]json.RawMessage `json:"settings,omitempty"`
}

// onBar returns the widgets on the bar, in the order that Omarchy looks through them.
func onBar(h *Host) ([]placed, error) {
	var file struct {
		Bar struct {
			Layout map[string]json.RawMessage
		}
	}
	text, err := h.Text(h.Home(shellConfig))
	if err == nil && strings.TrimSpace(text) == "" {
		text, err = h.Text(shellDefaults)
	}
	if err != nil {
		return nil, err
	}
	if err := json.Unmarshal([]byte(text), &file); err != nil {
		return nil, fmt.Errorf("~/%s: %w", shellConfig, err)
	}
	var out []placed
	for _, section := range barSections {
		var entries []json.RawMessage
		_ = json.Unmarshal(file.Bar.Layout[section], &entries)
		for i, entry := range entries {
			// One without settings may be only its id.
			w := placed{Section: section, Index: i}
			if json.Unmarshal(entry, &w.ID) != nil && json.Unmarshal(entry, &w.Settings) == nil {
				_ = json.Unmarshal(w.Settings["id"], &w.ID)
				delete(w.Settings, "id")
			}
			out = append(out, w)
		}
	}
	return out, nil
}

type plugin struct {
	ID, Name, Description string
	SourceDir             string
	BarWidgetPath         string
	BarWidget             struct{ Description string }
	clonedFrom            string
}

// barPlugins returns the plugins that have a widget for the bar.
func barPlugins(h *Host) ([]plugin, error) {
	if !h.Has(pluginCatalog) {
		return nil, Absent("this version of Omarchy doesn't have widgets to choose from")
	}
	var all []plugin
	if err := askJSON(h, &all, pluginCatalog); err != nil {
		return nil, err
	}
	// Blank space can be there many times, and one switch says nothing about which.
	all = slices.DeleteFunc(all, func(p plugin) bool { return p.BarWidgetPath == "" || p.ID == "omarchy.spacer" })
	for i, p := range all {
		if strings.HasPrefix(p.ID, "omarchy.") {
			continue
		}
		var manifest struct{ Omarchy struct{ ClonedFrom string } }
		text, _ := h.Text(p.SourceDir + "/manifest.json")
		_ = json.Unmarshal([]byte(text), &manifest)
		all[i].clonedFrom = manifest.Omarchy.ClonedFrom
	}
	return all, nil
}

// firstOnBar is the first widget with an id, in that order. missing says that there is none.
func firstOnBar(h *Host, id, missing string) (placed, error) {
	there, err := onBar(h)
	if err != nil {
		return placed{}, err
	}
	i := slices.IndexFunc(there, func(w placed) bool { return w.ID == id })
	if i < 0 {
		return placed{}, Absent(missing)
	}
	return there[i], nil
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
		if slices.ContainsFunc(all, func(copy plugin) bool { return copy.clonedFrom == p.ID && on(copy.ID) }) {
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
		if d := strings.Compare(strings.ToLower(a["name"].(string)), strings.ToLower(b["name"].(string))); d != 0 {
			return d
		}
		return strings.Compare(a["id"].(string), b["id"].(string))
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

// putBack turns a widget on, as it was before it was turned off.
func putBack(h *Host, id string) error {
	var was placed
	var kept bool
	if err := editGone(h, func(gone map[string]placed) { was, kept = gone[id] }); err != nil {
		return err
	}
	if !kept {
		return h.Run("omarchy-plugin-enable", id)
	}
	if err := h.Run("omarchy-plugin-enable", id, "--section", was.Section, "--index", strconv.Itoa(was.Index)); err != nil {
		return err
	}
	for _, key := range slices.Sorted(maps.Keys(was.Settings)) {
		if err := h.Run("omarchy-bar", "set", id, key, string(was.Settings[key]), "--json"); err != nil {
			return fmt.Errorf("it is on the bar, but without its settings: %w", err)
		}
	}
	return editGone(h, func(gone map[string]placed) { delete(gone, id) })
}

// editGone changes what is kept of the widgets that were turned off.
func editGone(h *Host, change func(map[string]placed)) error {
	return h.Edit(h.Home(widgetsFile), func(text string) (string, error) {
		gone := map[string]placed{}
		if text != "" {
			if err := json.Unmarshal([]byte(text), &gone); err != nil {
				return "", fmt.Errorf("~/%s: %w", widgetsFile, err)
			}
		}
		change(gone)
		if len(gone) == 0 {
			return "", nil
		}
		out, err := json.Marshal(gone)
		return string(out) + "\n", err
	})
}
