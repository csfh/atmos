package drawings

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/arrange"
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
)

func TestADisplayIsMovedAmongTheOthers(t *testing.T) {
	beside := func(name string, x float64) metric.Row {
		return metric.Row{"name": name, "called": name + " by hand", "x": x, "y": 0.0, "width": 1920.0, "height": 1080.0}
	}
	m := machine.Machine{Readings: map[string]metric.Reading{
		displays: {State: metric.OK, Rows: []metric.Row{beside("DP-1", 0), beside("DP-2", 1920)}},
	}}
	now := standing(m)
	name := now[0].Name
	still := Rearranged(m, name, Move{})
	if still.Does != nil || len(still.Displays) != len(now) || still.Displays[0].Called == "" {
		t.Errorf("one that wasn't moved gives %+v", still)
	}
	moved := false
	for _, way := range []arrange.Point{{X: 1}, {X: -1}, {Y: 1}, {Y: -1}} {
		got := Rearranged(m, name, Move{Step: way})
		if got.Does != nil {
			moved = true
			if got.Does.Name != "displays.arrange" || got.Does.Arg("layout") == "" {
				t.Errorf("a step to %v asks for %v", way, got.Does)
			}
		}
	}
	if !moved {
		t.Error("the arrow keys move nothing")
	}
}
