package metrics

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const ownPlugins = ".config/omarchy/plugins"

func init() {
	// Both ask in the terminal: a plugin can do whatever the user can, and there its changes are shown.
	Offer(Action{Name: "bar.add_plugin", Queue: "bar widgets", Run: func(h *Host, _ Args) (string, error) {
		return "", inTerminal(h, "omarchy-plugin-add")
	}})
	Offer(Action{Name: "bar.update_plugins", Queue: "bar widgets", Run: func(h *Host, _ Args) (string, error) {
		folders, _ := h.List(h.Home(ownPlugins))
		if !slices.ContainsFunc(folders, func(name string) bool { return h.Exists(h.Home(path.Join(ownPlugins, name, ".git"))) }) {
			return "", errors.New("no plugin was added by its address")
		}
		return "", inTerminal(h, "omarchy-plugin-update")
	}})
	Offer(Action{Name: "bar.remove_plugin", Queue: "bar widgets", Takes: []Column{TextColumn("id")}, Changes: named(func(h *Host, a Args) string {
		all, _ := widgets(h)
		return called(all, "id", a.Text("id"))
	}), Run: removePlugin})
}

// isOwn is whether the user added a plugin. One that is only linked there is worked on elsewhere, or belongs to
// an app.
func (p plugin) isOwn(h *Host) bool {
	if path.Dir(p.SourceDir) != h.Home(ownPlugins) {
		return false
	}
	is, err := os.Lstat(h.Path(p.SourceDir))
	return err == nil && is.IsDir()
}

// removePlugin takes the widget of a plugin off the bar, and puts the plugin in the trash. Omarchy's own command
// deletes some for good.
func removePlugin(h *Host, a Args) (string, error) {
	id := a.Text("id")
	all, err := barPlugins(h)
	if err != nil {
		return "", err
	}
	at := slices.IndexFunc(all, func(p plugin) bool { return p.ID == id })
	if at < 0 || !all[at].isOwn(h) {
		return "", errors.New("only plugins that you have added can be removed")
	}
	// If the rest fails it can be turned on again, with its place and its settings.
	if _, err := setWidget(h, Args{"id": id, "on": false}); err != nil {
		return "", err
	}
	if err := throwAway(h, all[at].SourceDir); err != nil {
		return "", fmt.Errorf("it is off the bar, but still installed: %w", err)
	}
	return "", errors.Join(
		editGone(h, func(gone map[string]placed) { delete(gone, id) }),
		h.Run("omarchy-shell", "shell", "rescanPlugins"),
	)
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
