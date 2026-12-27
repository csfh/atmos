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

// labelled are options as `value: label`.
func labelled(all []metric.Option) []string {
	out := make([]string, len(all))
	for i, o := range all {
		out[i] = o.Value + ": " + o.Label
	}
	return out
}

// A scale tells how much fits on the display as it stands. One that was set by hand may leave a part of a point.
func TestScalesTellHowMuchFits(t *testing.T) {
	for _, c := range []struct {
		m    monitor
		want []string
	}{
		{monitor{Width: 3840, Height: 2160, Scale: 2}, []string{
			"1: 1× (3840 × 2160)", "1.25: 1.25× (like 3072 × 1728)", "1.5: 1.5× (like 2560 × 1440)", "1.6: 1.6× (like 2400 × 1350)",
			"2: 2× (like 1920 × 1080)", "2.5: 2.5× (like 1536 × 864)", "3: 3× (like 1280 × 720)", "4: 4× (like 960 × 540)",
		}},
		{monitor{Width: 1920, Height: 1080, Scale: 1.5, Transform: 1}, []string{
			"1: 1× (1080 × 1920)", "1.25: 1.25× (like 864 × 1536)", "1.5: 1.5× (like 720 × 1280)", "1.6: 1.6× (like 675 × 1200)",
			"2: 2× (like 540 × 960)", "2.5: 2.5× (like 432 × 768)", "3: 3× (like 360 × 640)",
		}},
		{monitor{Width: 1000, Height: 700, Scale: 1.1}, []string{"1: 1× (1000 × 700)", "1.1: 1.1×", "1.25: 1.25× (like 800 × 560)"}},
	} {
		if got := labelled(c.m.scaling()); !slices.Equal(got, c.want) {
			t.Errorf("%v: %q", c.m, got)
		}
	}
}

// A television has the same size at many rates. Each size is there once, at the rate that is nearest to that now.
func TestSizesAndRatesAreChosenApart(t *testing.T) {
	m := monitor{Width: 3840, Height: 2160, RefreshRate: 59.94, AvailableModes: []string{
		"3840x2160@120.00Hz", "3840x2160@59.94Hz", "1920x1080@120.00Hz", "1920x1080@60.00Hz", "1920x1080@24.00Hz", "odd",
	}}
	if got, want := labelled(m.resolutions()), []string{"3840x2160@59.94: 3840 × 2160", "1920x1080@60: 1920 × 1080"}; !slices.Equal(got, want) {
		t.Errorf("%q", got)
	}
	if got, want := labelled(m.rates()), []string{"3840x2160@120: 120 Hz", "3840x2160@59.94: 59.94 Hz"}; !slices.Equal(got, want) {
		t.Errorf("%q", got)
	}
}

func TestARateAloneIsToldAsOne(t *testing.T) {
	size := metric.Words{Was: "a size", Now: "another"}
	if got := onlyRate("3840x2160@59.94", "3840x2160@120", size); got != (metric.Words{What: "Refresh rate", Was: "59.94 Hz", Now: "120 Hz"}) {
		t.Errorf("%+v", got)
	}
	if got := onlyRate("3840x2160@60", "1920x1080@120", size); got != size {
		t.Errorf("a new size is told as %+v", got)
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
