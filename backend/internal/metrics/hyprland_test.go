package metrics

import (
	"encoding/json"
	"os"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Hyprland tells a switch as a flag, as a number, or as two of them that are zero while it is off.
func TestWhatHyprlandCallsOn(t *testing.T) {
	for said, want := range map[string]bool{
		`{"bool": true}`: true, `{"bool": false}`: false, `{"int": 1}`: true, `{"int": 0}`: false,
		`{"vec2": [1, 1]}`: true, `{"vec2": [0, 0]}`: false, `{}`: false,
	} {
		var a hyprAnswer
		if err := json.Unmarshal([]byte(said), &a); err != nil || a.flag() != want {
			t.Errorf("%s: %v, %v", said, a.flag(), err)
		}
	}
}

// Omarchy's shortcut removes the gaps whatever was set for them, so its file has the last word.
func TestGapsCanBeRemovedWhateverTheirSize(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	lines := func() []string {
		text, _ := h.Fresh().Text(h.Home(hyprFile))
		return strings.Split(strings.TrimRight(text, "\n"), "\n")
	}
	set := func(setting, code string) {
		t.Helper()
		if _, err := setHyprLine(h, setting, code); err != nil {
			t.Fatal(err)
		}
	}
	set("decoration.dim_inactive", "dim")
	if all := lines(); slices.Contains(all, noGapsLine) {
		t.Errorf("without a gap of its own: %q", all)
	}
	set("general.gaps_in", "four")
	set("input.left_handed", "left")
	set("general.gaps_in", "five")
	all := lines()
	if n := len(all); n != 5 || all[n-1] != noGapsLine || all[2] != "five"+hyprMark+"general.gaps_in" {
		t.Errorf("%q", all)
	}
	set("general.gaps_in", "")
	if all := lines(); slices.Contains(all, noGapsLine) {
		t.Errorf("once there is none: %q", all)
	}
	if said, err := Mend(h.Fresh()); said != "" || err != nil {
		t.Errorf("there is nothing to mend: %q, %v", said, err)
	}
	// A file from before gets it with the switch, or with any other change.
	old := hyprHeader + "four" + hyprMark + "general.gaps_in\nleft" + hyprMark + "input.left_handed\n"
	if err := os.WriteFile(h.Path(h.Home(hyprFile)), []byte(old), 0o644); err != nil {
		t.Fatal(err)
	}
	if err := removeGaps(h, true); err != nil {
		t.Fatal(err)
	}
	if all := lines(); len(all) != 4 || all[3] != noGapsLine {
		t.Errorf("%q", all)
	}
}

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
