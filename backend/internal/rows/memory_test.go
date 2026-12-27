package rows

import (
	"fmt"
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
)

// Eight modules that are alike are one row. As many as fit in a desktop are not, and none that differ.
func TestManyEqualMemoryModulesAreOneRow(t *testing.T) {
	said := func(sizes ...float64) []string {
		var rows []metric.Row
		for i, gigabytes := range sizes {
			rows = append(rows, metric.Row{"slot": fmt.Sprintf("Slot %d", i), "size": gigabytes * 1073741824,
				"kind": "DDR5", "speed": "8000 MT/s", "maker": "Micron"})
		}
		m := machinetest.Table(machinetest.MadeUp(), "hardware.memory", rows...)
		var out []string
		for _, e := range Memory(m) {
			out = append(out, fmt.Sprintf("%s | %s | %s", e.Title, e.Detail.String(), e.Value))
		}
		return out
	}
	sixteen := func(n int) []float64 {
		out := make([]float64, n)
		for i := range out {
			out[i] = 16
		}
		return out
	}
	if got := said(sixteen(8)...); !sameStrings(got, []string{"8 modules of 16 GB | Micron · DDR5 · 8000 MT/s | 128 GB"}) {
		t.Errorf("eight alike: %q", got)
	}
	if got := said(sixteen(4)...); len(got) != 4 || got[0] != "Slot 0 | Micron · DDR5 · 8000 MT/s | 16 GB" {
		t.Errorf("four alike: %q", got)
	}
	if got := said(16, 16, 16, 16, 16, 32); len(got) != 6 {
		t.Errorf("six differing: %q", got)
	}
	if got := said(); len(got) != 0 {
		t.Errorf("none: %q", got)
	}
}
