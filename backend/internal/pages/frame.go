package pages

import (
	"strconv"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
)

// Around are the metrics that a frame is made from.
var Around = []string{
	"accessibility.high_contrast", "accessibility.reduce_motion", "appearance.colors", "appearance.text_size",
	"apps.installed", "atmos.changes", "atmos.chart_span", "atmos.compact_sidebar", "atmos.favorites",
	"atmos.list_orders", "diagnostics.problems", "history.collecting", "windows.rounding",
}

// Frame is what is around the pages.
func Frame(m machine.Machine) view.Frame {
	out := view.Frame{
		Attention: map[string]view.Attention{}, Trials: trials(m), Favorites: starred(m), Look: look(m), Kept: kept(m),
	}
	for _, page := range All {
		if count := Attention(m, page.Slug); count > 0 {
			out.Attention[page.Slug] = view.Attention{Count: count, Says: NeedAttention(count)}
		}
	}
	if len(out.Trials) == 0 {
		out.Undo, out.Redo = next(m, "undo"), next(m, "redo")
	}
	return out
}

// next is the name of the change that would be undone or made again.
func next(m machine.Machine, which string) string {
	for _, r := range m.Rows("atmos.changes") {
		if r.Text("next") == which {
			return Tell(m, r).Name()
		}
	}
	return ""
}

// starred are the favorite pages. An older Atmos may have had others.
func starred(m machine.Machine) []string {
	out := []string{}
	slugs, _ := m.Text("atmos.favorites")
	for slug := range strings.FieldsSeq(slugs) {
		if page, ok := Named(slug); ok && CanBeFavorite(page.Slug) {
			out = append(out, page.Slug)
		}
	}
	return out
}

// CanBeFavorite is whether a page can be a favorite. Those that list them would only lead to themselves.
func CanBeFavorite(slug string) bool { return slug != homePage.Slug && slug != favoritesPage.Slug }

func look(m machine.Machine) view.Look {
	out := view.Look{
		TextSize: number(m, "appearance.text_size"), Rounding: number(m, "windows.rounding"),
		Still: m.On("accessibility.reduce_motion"), Contrast: m.On("accessibility.high_contrast"),
	}
	if colors := m.Rows("appearance.colors"); len(colors) > 0 {
		out.Colors = map[string]string{}
		for _, r := range colors {
			out.Colors[r.Text("name")] = r.Text("value")
		}
	}
	return out
}

func kept(m machine.Machine) view.Kept {
	out := view.Kept{Compact: flag(m, "atmos.compact_sidebar"), Recording: flag(m, "history.collecting")}
	out.Span, _ = m.Text("atmos.chart_span")
	orders, _ := m.Text("atmos.list_orders")
	for order := range strings.SplitSeq(orders, ", ") {
		table, at, _ := strings.Cut(order, " ")
		if by, err := strconv.Atoi(at); err == nil {
			if out.Orders == nil {
				out.Orders = map[string]int{}
			}
			out.Orders[table] = by
		}
	}
	return out
}

func number(m machine.Machine, name string) *float64 {
	if v, ok := m.Number(name); ok {
		return &v
	}
	return nil
}

func flag(m machine.Machine, name string) *bool {
	if v, ok := m.Value(name).(bool); ok {
		return &v
	}
	return nil
}
