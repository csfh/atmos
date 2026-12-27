package rows

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
)

// Somebody who doesn't see which row a slider is in knows whose brightness it is, also of two of the same make.
func TestTheBrightnessOfEachDisplayHasANameOfItsOwn(t *testing.T) {
	screen := func(name string) metric.Row {
		return metric.Row{"name": name, "title": "Dell U2720Q", "called": "Dell U2720Q (" + name + ")", "on": true}
	}
	named := func(rows ...metric.Row) (names []string) {
		for _, entry := range Displays(machinetest.Table(machinetest.MadeUp(), "displays.connected", rows...)) {
			if entry.Slide != nil {
				names = append(names, entry.Slide.Name)
			}
		}
		return names
	}
	two := named(screen("DP-1"), screen("DP-2"))
	if len(two) != 2 || two[0] != "Brightness of Dell U2720Q (DP-1)" || two[0] == two[1] {
		t.Errorf("they are called %q", two)
	}
	if one := named(screen("DP-1")); len(one) != 0 {
		t.Errorf("the only display has %q in its row", one)
	}
}
