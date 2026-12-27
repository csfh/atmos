package rows

import (
	"testing"

	"github.com/csfh/atmos/backend/internal/machinetest"
	"github.com/csfh/atmos/backend/internal/metric"
)

// The update channel in use says so, and the others can be switched to, after a question.
func TestAnUpdateChannelIsSwitchedTo(t *testing.T) {
	shown := func(now string, ids ...string) []string {
		var rows []metric.Row
		for _, id := range ids {
			rows = append(rows, metric.Row{"id": id, "on": id == now})
		}
		var out []string
		for _, e := range Channels(machinetest.Table(machinetest.MadeUp(), "system.channels", rows...)) {
			title := ""
			if len(e.Buttons) > 0 && e.Buttons[0].Asks != nil {
				title = e.Buttons[0].Asks.Title
			}
			out = append(out, e.Title+"|"+e.Value+"|"+title)
		}
		return out
	}
	want := []string{"Stable|In use|", "Release candidate||Switch to the release candidate channel?", "Edge||Switch to the edge channel?"}
	got := shown("stable", "stable", "rc", "edge")
	for i := range want {
		if i >= len(got) || got[i] != want[i] {
			t.Fatalf("got %q, want %q", got, want)
		}
	}
	// Without knowing which it is, each can be chosen.
	for _, s := range shown("unknown", "stable", "rc", "edge") {
		if s[len(s)-1] == '|' {
			t.Errorf("%q can't be chosen", s)
		}
	}
	if got := shown("dev", "stable", "rc", "edge", "dev"); got[3] != "Development|In use|" {
		t.Errorf("got %q", got[3])
	}
}
