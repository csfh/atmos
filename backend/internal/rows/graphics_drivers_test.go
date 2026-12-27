package rows

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
)

// A driver that has a version of its own tells it. Those of the kernel have none.
func TestADriverTellsItsVersion(t *testing.T) {
	row := func(address, driver string, version any) metric.Row {
		r := metric.Row{"address": address, "name": "Card", "driver": driver}
		if version != nil {
			r["version"] = version
		}
		return r
	}
	m := machinetest.Table(machinetest.MadeUp(), "hardware.graphics",
		row("1", "amdgpu", nil), row("2", "nvidia", "590.44.01"), row("3", "", nil))
	type said struct {
		value string
		alert bool
	}
	var got []said
	for _, e := range GraphicsDrivers(m) {
		got = append(got, said{e.Value, e.Alert})
	}
	want := []said{{"amdgpu", false}, {"nvidia 590.44.01", false}, {"No driver", true}}
	if len(got) != len(want) {
		t.Fatalf("got %v, want %v", got, want)
	}
	for i := range want {
		if got[i] != want[i] {
			t.Errorf("%d: got %v, want %v", i, got[i], want[i])
		}
	}
}
