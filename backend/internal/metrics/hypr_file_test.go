package metrics

import (
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// A line that says what goes without it would only win over what somebody writes in a file of their own later.
func TestASettingSetBackLeavesNoLine(t *testing.T) {
	root := machine(t, "before")
	h := metric.NewHost(root, time.Now())
	set := func(option string, value any) string {
		t.Helper()
		if err := setHyprOption(h, option, value); err != nil {
			t.Fatal(err)
		}
		return hyprLine(h.Fresh(), option)
	}
	for option, values := range map[string][3]any{ // as it is, and two others
		"general.gaps_in": {5.0, 9.0, 12.0}, "input.left_handed": {false, true, true}, "input.kb_layout": {"us,dk", "dk", "us"},
	} {
		usual, one, two := values[0], values[1], values[2]
		if line := set(option, usual); line != "" {
			t.Errorf("%s was that already: %s", option, line)
		}
		note := hyprWithout + luaValue(usual)
		if line := set(option, one); !strings.HasSuffix(line, note) {
			t.Errorf("%s: %s", option, line)
		}
		if line := set(option, two); !strings.HasSuffix(line, note) || strings.Count(line, hyprWithout) != 1 {
			t.Errorf("%s, once more: %s", option, line)
		}
		if line := set(option, usual); line != "" {
			t.Errorf("%s is back: %s", option, line)
		}
	}
	// What an older Atmos wrote doesn't say what goes without it, so it stays.
	if _, err := setHyprLine(h, "general.gaps_in", "hl.config({ general = { gaps_in = 4 } })"); err != nil {
		t.Fatal(err)
	}
	if line := set("general.gaps_in", 5.0); line != "hl.config({ general = { gaps_in = 5 } })" {
		t.Error(line)
	}
}

// Without a file of Hyprland's own to load it from, a line would only wait there and count at some later time.
func TestALineThatCannotBeLoadedDoesNotStay(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	if err := configure(h, "general.border_size", "hl.config({})", nil); err == nil {
		t.Error("it says that it is set")
	}
	if line := hyprLine(h.Fresh(), "general.border_size"); line != "" {
		t.Errorf("%q stays", line)
	}
}
