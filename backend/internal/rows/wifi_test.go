package rows

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
)

// Connect asks no password of a saved network, which nothing else would explain.
func TestANetworkSaysWhetherItIsKnown(t *testing.T) {
	row := func(name string, connected, saved bool) metric.Row {
		return metric.Row{"name": name, "signal": 90.0, "secure": true, "connected": connected, "saved": saved}
	}
	m := machinetest.Table(machinetest.MadeUp(), "network.wifi_networks",
		row("Home", true, true), row("Work", false, true), row("Cafe", false, false))
	var got []string
	var fields []int
	for _, e := range Wifi(m) {
		got = append(got, e.Detail.String())
		count := 0
		if asks := e.Buttons[0].Asks; asks != nil {
			count = len(asks.Fields)
		}
		fields = append(fields, count)
	}
	want := []string{"Connected · Strong · Secured", "Saved · Strong · Secured", "Strong · Secured"}
	if !sameStrings(got, want) {
		t.Errorf("details %q, want %q", got, want)
	}
	if fields[0] != 0 || fields[1] != 0 || fields[2] != 1 {
		t.Errorf("fields %v, want the password only for the last", fields)
	}
}
