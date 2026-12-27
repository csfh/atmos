package metrics

import (
	"encoding/json"
	"fmt"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// ownSettings holds what Omarchy has no setting for and atmosd does itself.
const ownSettings = ".config/atmos/atmosd.json"

// own reads a setting that only atmosd knows.
func own[T any](h *Host, name string, usual T) (T, error) {
	text, err := h.Text(h.Home(ownSettings))
	if err != nil || text == "" {
		return usual, err
	}
	var all map[string]json.RawMessage
	if err := json.Unmarshal([]byte(text), &all); err != nil {
		return usual, fmt.Errorf("%s: %w", ownSettings, err)
	}
	if all[name] == nil {
		return usual, nil
	}
	v := usual
	if err := json.Unmarshal(all[name], &v); err != nil {
		return usual, fmt.Errorf("%s: %s: %w", ownSettings, name, err)
	}
	return v, nil
}

// setOwn leaves out what is as usual, and the file when nothing is left.
func setOwn[T comparable](h *Host, name string, v, usual T) error {
	return h.Edit(h.Home(ownSettings), func(text string) (string, error) {
		all := map[string]any{}
		if text != "" {
			if err := json.Unmarshal([]byte(text), &all); err != nil {
				return "", fmt.Errorf("%s: %w", ownSettings, err)
			}
		}
		if all[name] = v; v == usual {
			delete(all, name)
		}
		if len(all) == 0 {
			return "", nil
		}
		out, err := json.MarshalIndent(all, "", "  ")
		return string(out) + "\n", err
	})
}
