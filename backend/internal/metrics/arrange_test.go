package metrics

import (
	"encoding/json"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestArrange(t *testing.T) {
	root := machine(t, "before")
	file := filepath.Join(root, "hyprland.json")
	text, err := os.ReadFile(file)
	if err != nil {
		t.Fatal(err)
	}
	said := map[string]json.RawMessage{}
	if err := json.Unmarshal(text, &said); err != nil {
		t.Fatal(err)
	}
	// Beside the built-in one, of 1440 by 960 points, one that stands upright, and two without a place.
	said["monitors all"] = json.RawMessage(`[
		{"name": "eDP-1", "width": 2256, "height": 1504, "scale": 1.5667},
		{"name": "DP-1", "width": 3840, "height": 2160, "x": 1440, "scale": 2, "transform": 1, "mirrorOf": "none"},
		{"name": "DP-2", "width": 1920, "height": 1080, "scale": 1, "disabled": true},
		{"name": "DP-3", "width": 1920, "height": 1080, "scale": 1, "mirrorOf": "eDP-1"}]`)
	if text, err = json.Marshal(said); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(file, text, 0o644); err != nil {
		t.Fatal(err)
	}
	want := ": DP-1=1440x0 eDP-1=0x0 → DP-1=0x-960 eDP-1=1080x0, called Built-in display left of DP-1 → DP-1 left of Built-in display (on trial)"
	does, _, err := effect(metric.NewHost(root, time.Now()), "displays.arrange", args{"layout": "eDP-1=1080x0 DP-1=0x-960"})
	if toldOf(does) != want || err != nil {
		t.Errorf("it says that it changes %q, not %q, %v", toldOf(does), want, err)
	}
	for to, want := range map[string]string{
		"eDP-1=0x0 DP-1=1440x0":           "",
		"DP-1=0x-960 eDP-1=1080x0":        "",
		"eDP-1=0x0 DP-1=1400x0":           "eDP-1 and DP-1 would overlap",
		"eDP-1=0x0 DP-1=1500x0":           "each display must touch another one",
		"eDP-1=0x0 DP-1=1440x960":         "each display must touch another one", // at a corner
		"eDP-1=0x0":                       "the connected displays have changed",
		"eDP-1=0x0 eDP-1=1440x0":          "the connected displays have changed",
		"eDP-1=0x0 DP-2=1440x0":           "the connected displays have changed",
		"eDP-1=0x0 DP-1=1440x0;reboot":    `"DP-1=1440x0;reboot" is no place`,
		"eDP-1=0x0 DP-1=":                 `"DP-1=" is no place`,
		"eDP-1=0x0 DP-1=99999999999999x0": `"DP-1=99999999999999x0" is no place`,
	} {
		_ = os.Remove(filepath.Join(root, "did"))
		h := metric.NewHost(root, time.Now())
		got := ""
		if err := place(h, to); err != nil {
			got = err.Error()
		}
		if got != want {
			t.Errorf("%s: %q, not %q", to, got, want)
		}
		did := strings.TrimSpace(strings.Join(h.Did(), "\n"))
		if ran := did == "omarchy-hyprland-monitor-layout "+to; ran != (want == "") {
			t.Errorf("%s ran %q", to, did)
		}
	}
}

func TestDisplaysThatStandAsBeforeHaveOtherPositions(t *testing.T) {
	const left, above = "Dell left of LG", "Dell above LG"
	for words, what := range map[metric.Words]string{{Was: left, Now: left}: "Positions", {Was: above, Now: left}: "", {}: ""} {
		want := words
		want.What = what
		if got := onlyPlaces("", "", words); got != want {
			t.Errorf("%+v: %+v", words, got)
		}
	}
}

func TestAnArrangementIsToldInWords(t *testing.T) {
	all := []monitor{
		{Name: "DP-1", Make: "Dell", Width: 2000, Height: 1000, Scale: 1},
		{Name: "HDMI-A-1", Make: "LG", Width: 1000, Height: 1000, Scale: 1, X: 2000},
	}
	for layout, want := range map[string]string{
		"DP-1=0x0 HDMI-A-1=2000x0":  "Dell left of LG",
		"HDMI-A-1=0x0 DP-1=1000x0":  "LG left of Dell",
		"DP-1=0x0 HDMI-A-1=9x-1000": "LG above Dell",
		"DP-1=0x0 HDMI-A-1=100x100": "Dell, LG", // which can't be, but is told all the same
		"DP-1=0x0 gone=2000x0":      "DP-1=0x0 gone=2000x0",
		"":                          "",
	} {
		if got := arranged(all, layout); got != want {
			t.Errorf("%s: %q, not %q", layout, got, want)
		}
	}
}

func TestNoDisplaysFitTogether(t *testing.T) {
	if err := fits(nil); err != nil {
		t.Error(err)
	}
}
