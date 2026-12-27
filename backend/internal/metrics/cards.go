package metrics

import (
	"path/filepath"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// card is a graphics card: its folder below /sys, and its name for people.
type card struct{ dir, name string }

// address is where the card is plugged in, such as 0000:64:00.0.
func (c card) address(h *Host) string {
	device, err := filepath.EvalSymlinks(h.Path(c.dir))
	if err != nil {
		return ""
	}
	return filepath.Base(device)
}

func (c card) node() string { return filepath.Base(filepath.Dir(c.dir)) }

// cards lists the graphics cards, each with a name for people.
func cards(h *Host) ([]card, error) {
	names, err := h.List("/sys/class/drm")
	if err != nil {
		return nil, err
	}
	var out []card
	for _, name := range names {
		if number, ok := strings.CutPrefix(name, "card"); !ok || strings.ContainsFunc(number, func(r rune) bool { return r < '0' || r > '9' }) {
			continue
		}
		dir := "/sys/class/drm/" + name + "/device"
		out = append(out, card{dir: dir, name: cardName(h, dir, name)})
	}
	if len(out) == 0 {
		return nil, Lacks("graphics card")
	}
	return out, nil
}

// cardName finds a card in what lspci says, by its address.
func cardName(h *Host, dir, fallback string) string {
	device, err := filepath.EvalSymlinks(h.Path(dir))
	if err != nil {
		return fallback
	}
	for _, g := range graphics(h) {
		if g["address"] == filepath.Base(device) {
			return g.Text("name")
		}
	}
	return fallback
}
