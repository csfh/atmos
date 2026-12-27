package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Graphics are the graphics cards, with how much memory each has of its own.
func Graphics(m machine.Machine) []view.Entry {
	return each(m, "hardware.graphics", func(r metric.Row) view.Entry {
		value := ""
		if memory, ok := r["memory"].(float64); ok {
			value = words.Whole(words.InMemory(memory)) + " memory"
		}
		return view.Entry{Key: r.Text("address"), Title: r.Text("name"), Value: value}
	})
}
