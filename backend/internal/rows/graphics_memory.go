package rows

import (
	"math"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// GraphicsMemory is how much of its own memory each graphics card uses, of all that it has where that is known.
func GraphicsMemory(m machine.Machine) []view.Entry {
	cards := m.Rows("hardware.graphics")
	var out []view.Entry
	for _, s := range sensors(m, "gpu.memory_used") {
		e := view.Entry{Key: s.name, Title: s.name, Value: words.Number(metric.Bytes, s.v), Weight: math.Round(s.v)}
		if all, ok := cardMemory(cards, s.name); ok && all >= s.v && all > 0 {
			level := s.v / all
			e.Level = &level
			e.Value += " of " + words.Whole(words.InMemory(all))
		}
		out = append(out, e)
	}
	return out
}

// cardMemory is the memory of the first card of this name, if it is known.
func cardMemory(cards []metric.Row, name string) (float64, bool) {
	for _, card := range cards {
		if card.Text("name") == name {
			memory, ok := card["memory"].(float64)
			return memory, ok
		}
	}
	return 0, false
}
