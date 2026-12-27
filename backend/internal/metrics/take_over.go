package metrics

import (
	"cmp"
	"encoding/json"
	"errors"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// formerWindowFile is where an older window kept them, and nobody else could tell.
const formerWindowFile = ".config/atmos/window.json"

// TakeOver makes settings of what an older window kept in a file of its own, and removes that. One that can't be
// read stays.
func TakeOver(h *Host) error {
	file := h.Home(formerWindowFile)
	text, err := h.Text(file)
	if err != nil || text == "" {
		return err
	}
	had := struct {
		Favorites, Ignored, Turned []string
		Folded                     bool
		Span                       string
	}{Span: usualSpan}
	if err := json.Unmarshal([]byte(text), &had); err != nil {
		return err
	}
	for i, list := range had.Turned {
		if !strings.Contains(list, " ") { // once there were only two orders
			had.Turned[i] = list + " 1"
		}
	}
	if err := errors.Join(
		setOwn(h, favorites, strings.Join(had.Favorites, " "), ""),
		setOwn(h, ignored, strings.Join(had.Ignored, "\n"), ""),
		setOwn(h, listOrders, strings.Join(had.Turned, ", "), ""),
		setOwn(h, compactSidebar, had.Folded, false),
		setOwn(h, chartSpan, strings.ToLower(cmp.Or(had.Span, usualSpan)), usualSpan),
	); err != nil {
		return err
	}
	return h.Edit(file, func(string) (string, error) { return "", nil })
}
