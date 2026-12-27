package metrics

import (
	"encoding/json"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestDisplayTitle(t *testing.T) {
	for want, m := range map[string]monitor{
		"ASUSTek PA32QCV":           {Name: "DP-1", Make: "ASUSTek COMPUTER INC", Model: "PA32QCV"},
		"Dell U2723QE":              {Name: "DP-2", Make: "Dell Inc.", Model: "U2723QE"},
		"Samsung Odyssey G9":        {Name: "DP-3", Make: "Samsung Electric Company", Model: "Odyssey G9"},
		"Shenzhen Some VX1":         {Name: "DP-4", Make: "Shenzhen Some Co., Ltd.", Model: "VX1"},
		"Electronics X":             {Name: "DP-5", Make: "Electronics", Model: "X"},
		"Built-in display":          {Name: "eDP-1", Make: "BOE", Model: "0x0BCA"},
		"What it says about itself": {Name: "HDMI-A-1", Description: "What it says about itself"},
	} {
		if got := m.title(); got != want {
			t.Errorf("%q, not %q", got, want)
		}
	}
}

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
	want := ": DP-1=1440x0 eDP-1=0x0 → DP-1=0x-960 eDP-1=1080x0 (on trial)"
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

// A scale tells how much fits on the display as it stands. One that was set by hand may leave a part of a point.
func TestScalesTellHowMuchFits(t *testing.T) {
	for _, c := range []struct {
		m    monitor
		want []string
	}{
		{monitor{Width: 3840, Height: 2160, Scale: 2}, []string{
			"1=3840x2160", "1.25=3072x1728", "1.5=2560x1440", "1.6=2400x1350", "2=1920x1080", "2.5=1536x864", "3=1280x720", "4=960x540",
		}},
		{monitor{Width: 1920, Height: 1080, Scale: 1.5, Transform: 1}, []string{
			"1=1080x1920", "1.25=864x1536", "1.5=720x1280", "1.6=675x1200", "2=540x960", "2.5=432x768", "3=360x640",
		}},
		{monitor{Width: 1000, Height: 700, Scale: 1.1}, []string{"1=1000x700", "1.1", "1.25=800x560"}},
	} {
		if got := c.m.fitting(); !slices.Equal(got, c.want) {
			t.Errorf("%v: %q", c.m, got)
		}
	}
}

func TestNoDisplaysFitTogether(t *testing.T) {
	if err := fits(nil); err != nil {
		t.Error(err)
	}
}
