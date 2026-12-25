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
