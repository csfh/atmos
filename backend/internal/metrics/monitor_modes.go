package metrics

import (
	"cmp"
	"fmt"
	"math"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	setDisplay("displays.set_mode", "mode", "omarchy-hyprland-monitor-resolution", func(m monitor) string { return m.mode().String() }, monitor.modeNames, func(name string) string {
		size, rate, _ := strings.Cut(name, "@")
		return strings.Replace(size, "x", " × ", 1) + " at " + rate + " Hz"
	}, onlyRate)
}

// onlyRate is what to say of a change of the mode that left the size as it was.
func onlyRate(was, now string, words Words) Words {
	size, from, _ := strings.Cut(was, "@")
	other, to, _ := strings.Cut(now, "@")
	if size != other {
		return words
	}
	return Words{What: "Refresh rate", Was: from + " Hz", Now: to + " Hz"}
}

// mode is a size in pixels and a rate in hertz.
type mode struct{ width, height, rate float64 }

// size is how large it is, for people.
func (m mode) size() string { return fmt.Sprintf("%.0f × %.0f", m.width, m.height) }

func (m mode) String() string {
	return fmt.Sprintf("%.0fx%.0f@%s", m.width, m.height, decimal(m.rate))
}

// mode is what it shows now. As text it is written as Omarchy's command takes it.
func (m monitor) mode() mode { return mode{m.Width, m.Height, round(m.RefreshRate, 2)} }

// size is how much room it takes among the others.
func (m monitor) size() (w, h int) {
	if m.Disabled || m.Scale <= 0 || m.MirrorOf != "" && m.MirrorOf != "none" {
		return 0, 0
	}
	w, h = int(math.Round(m.Width/m.Scale)), int(math.Round(m.Height/m.Scale))
	if m.Transform%2 == 1 {
		return h, w
	}
	return w, h
}

// modes lists what the screen offers once each, the largest first.
func (m monitor) modes() []mode {
	all := []mode{m.mode()}
	for _, text := range m.AvailableModes { // such as 2256x1504@59.99Hz
		var one mode
		if _, err := fmt.Sscanf(text, "%fx%f@%f", &one.width, &one.height, &one.rate); err == nil {
			one.rate = round(one.rate, 2)
			all = append(all, one)
		}
	}
	slices.SortFunc(all, func(a, b mode) int {
		return cmp.Or(cmp.Compare(b.width*b.height, a.width*a.height), cmp.Compare(b.width, a.width), cmp.Compare(b.rate, a.rate))
	})
	return slices.Compact(all)
}

// modeNames are the modes by the names that they are chosen by.
func (m monitor) modeNames() []string {
	names := []string{}
	for _, one := range m.modes() {
		names = append(names, one.String())
	}
	return names
}

// resolutions has each size that the screen offers once, as a television has a dozen rates for the same. Another one
// than now comes with the rate that is nearest to that now.
func (m monitor) resolutions() []Option {
	far := func(one mode) float64 { return abs(one.rate - m.mode().rate) }
	var nearest []mode
	for _, one := range m.modes() {
		i := slices.IndexFunc(nearest, func(had mode) bool { return had.size() == one.size() })
		if i < 0 {
			nearest = append(nearest, one)
		} else if far(one) < far(nearest[i]) {
			nearest[i] = one
		}
	}
	out := make([]Option, len(nearest))
	for i, one := range nearest {
		out[i] = Option{Value: one.String(), Label: one.size()}
	}
	return out
}

// rates are those that the screen has for the size it shows now.
func (m monitor) rates() []Option {
	out := []Option{}
	for _, one := range m.modes() {
		if one.size() == m.mode().size() {
			out = append(out, Option{Value: one.String(), Label: decimal(one.rate) + " Hz"})
		}
	}
	return out
}
