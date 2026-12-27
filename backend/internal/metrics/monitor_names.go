package metrics

import (
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// legal are the words at the end of a maker's name that nobody says.
var legal = []string{"inc", "corp", "corporation", "co", "ltd", "llc", "gmbh", "company", "computer", "electronics", "electric"}

// title is what people call a display: `ASUSTek PA32QCV`. The panel of a laptop has only a code.
func (m monitor) title() string {
	for _, inside := range []string{"eDP", "LVDS", "DSI"} {
		if strings.HasPrefix(m.Name, inside) {
			return "Built-in display"
		}
	}
	maker := strings.Fields(m.Make)
	for len(maker) > 1 && slices.Contains(legal, strings.ToLower(strings.Trim(maker[len(maker)-1], ".,"))) {
		maker = maker[:len(maker)-1]
	}
	if title := strings.TrimSpace(strings.TrimRight(strings.Join(maker, " "), ",") + " " + m.Model); title != "" {
		return title
	}
	return m.Description
}

// called is what to call a display among all. Two of one model are told apart by where they are plugged in.
func (m monitor) called(all []monitor) string {
	title := m.title()
	switch {
	case title == "":
		return m.Name
	case slices.ContainsFunc(all, func(other monitor) bool { return other.Name != m.Name && other.title() == title }):
		return title + " (" + m.Name + ")"
	}
	return title
}

// displayName is what the one is called that is plugged in there.
func displayName(h *Host, name string) string {
	all, _ := monitors(h)
	if i := slices.IndexFunc(all, func(m monitor) bool { return m.Name == name }); i >= 0 {
		return all[i].called(all)
	}
	return name
}
