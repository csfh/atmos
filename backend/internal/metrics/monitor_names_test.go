package metrics

import (
	"os"
	"path/filepath"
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

// Of two displays of one model the log, and the bar that asks whether to keep a change, say which.
func TestTwinDisplaysAreToldApart(t *testing.T) {
	root := t.TempDir()
	twin := `"make": "Dell Inc.", "model": "U2720Q", "width": 3840, "height": 2160, "scale": 1.5`
	said := `{"monitors all": [{"name": "eDP-1"}, {"name": "DP-1", ` + twin + `}, {"name": "DP-2", ` + twin + `}]}`
	if err := os.WriteFile(filepath.Join(root, "hyprland.json"), []byte(said), 0o644); err != nil {
		t.Fatal(err)
	}
	h := metric.NewHost(root, time.Now())
	for want, c := range map[string]struct {
		action string
		given  args
	}{
		"Dell U2720Q (DP-2): 1.5 → 2, called 1.5× → 2× (on trial)": {"displays.set_scale", args{"display": "DP-2", "scale": "2"}},
		"Dell U2720Q (DP-1):  → 40%":                               {"displays.set_brightness", args{"display": "DP-1", "brightness": 40.0}},
		"Built-in display:  → 40%":                                 {"displays.set_brightness", args{"display": "eDP-1", "brightness": 40.0}},
		"DP-9:  → 40%":                                             {"displays.set_brightness", args{"display": "DP-9", "brightness": 40.0}},
		"Workspace 3:  → Dell U2720Q (DP-2)":                       {"workspaces.assign", args{"workspace": "3", "display": "DP-2", "persistent": false}},
	} {
		if does, _, _ := effect(h, c.action, c.given); toldOf(does) != want {
			t.Errorf("%q, not %q", toldOf(does), want)
		}
	}
}
