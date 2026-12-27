package drawings

import (
	"cmp"
	"fmt"
	"strings"

	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/view"
	"github.com/csfh/atmos/backend/internal/words"
)

// Tile is a switch as large as a tile.
type Tile struct {
	Setting string `json:"setting"`
	Label   string `json:"label"`
	Reading bool   `json:"reading,omitempty"`
	// Says is what it is for now, and More that it isn't only on or off.
	Says string `json:"says"`
	More bool   `json:"more,omitempty"`
	// Switch is nil where it isn't known.
	Switch *view.Switch `json:"switch,omitempty"`
}

var tiles = []Tile{
	{Setting: "appearance.dark", Label: "Dark mode"},
	{Setting: "displays.night_light", Label: "Night light"},
	{Setting: "notifications.do_not_disturb", Label: "Do Not Disturb"},
	{Setting: "network.wifi", Label: "Wi-Fi"},
	{Setting: "bluetooth.powered", Label: "Bluetooth"},
	{Setting: "audio.muted", Label: "Mute"},
}

// Quick are the switches that are needed most often.
func Quick(m machine.Machine) any {
	out := make([]Tile, 0, len(tiles))
	for _, tile := range tiles {
		out = append(out, tile.show(m))
	}
	return out
}

func (t Tile) show(m machine.Machine) Tile {
	remark := words.Remark(m.Reading(t.Setting))
	on, known := m.Value(t.Setting).(bool)
	switch {
	case pending(m, t.Setting):
		t.Reading = true
		return t
	case !known:
		t.Says = cmp.Or(remark, unknown)
		return t
	case remark == "" && on:
		remark = connected(m, t.Setting)
	}
	t.Switch = &view.Switch{On: on, Turns: view.Set(t.Setting, !on), Back: view.Set(t.Setting, on)}
	t.Says, t.More = cmp.Or(remark, map[bool]string{true: "On", false: "Off"}[on]), remark != ""
	return t
}

// connected is what Wi-Fi or Bluetooth is connected to, which says more than that it is on.
func connected(m machine.Machine, setting string) string {
	switch setting {
	case "network.wifi":
		name, _ := m.Text("network.wifi_name")
		return name
	case "bluetooth.powered":
		var names []string
		for _, device := range m.Rows("bluetooth.devices") {
			if device.Flag("connected") {
				names = append(names, device.Text("name"))
			}
		}
		if len(names) > 1 {
			return fmt.Sprint(len(names), " devices")
		}
		return strings.TrimSpace(strings.Join(names, ""))
	}
	return ""
}
