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
