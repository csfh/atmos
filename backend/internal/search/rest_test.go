package search

import (
	"fmt"
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
)

// The shortcuts of the desktop and of the window have one search on their page, so the way to the rest counts both.
func TestTheWayToTheRestCountsWhatItsSearchFinds(t *testing.T) {
	desktop := func(does string) (rows []metric.Row) {
		for i := range 11 {
			keys := fmt.Sprintf("Super + F%d", i+1)
			rows = append(rows, metric.Row{"id": keys, "keys": keys, "does": fmt.Sprintf(does, i), "also": []string{}})
		}
		return rows
	}
	for does, of := range map[string]int{"Thing %d": 0, "Open the drawer %d": 11} {
		m := machinetest.Table(machinetest.MadeUp(), "keys.shortcuts", desktop(does)...)
		window, _ := item("keybindings", "list window")
		want := of + len(sought(window.Entries(m), "the"))
		var ways []found
		for _, f := range results(m, "the") {
			if f.isThing && f.thing.look == "all" {
				ways = append(ways, f)
			}
		}
		if len(ways) != 1 || ways[0].key != "list keys.shortcuts" || ways[0].thing.name != fmt.Sprintf("Show all %d", want) {
			t.Errorf("%s: the ways to the rest are %v, want one to all %d", does, ways, want)
		}
	}
}
