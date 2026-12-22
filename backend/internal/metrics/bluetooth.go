package metrics

import (
	"cmp"
	"slices"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const bluez = Service("org.bluez")

func init() {
	Register(Toggle{
		Name: "bluetooth.powered",
		On:   bluez,
		Read: bluetoothPowered,
		Keep: 500,
	})
	Register(Table{
		Name: "bluetooth.devices",
		Columns: []Column{
			TextColumn("address"),
			TextColumn("name"),
			FlagColumn("connected"),
			NumberColumn("battery", Percent).Optional(),
		},
		Key:  "address",
		On:   bluez,
		Read: bluetoothDevices,
	})
}

// bluetoothPowered is whether any adapter is on.
func bluetoothPowered(h *Host) (bool, error) {
	objects, err := h.Objects(bluez)
	if err != nil {
		return false, err
	}
	found, on := false, false
	for _, interfaces := range objects {
		if adapter, ok := interfaces["org.bluez.Adapter1"]; ok {
			powered, _ := adapter["Powered"].(bool)
			found, on = true, on || powered
		}
	}
	if !found {
		return false, Absent("no Bluetooth adapter")
	}
	return on, nil
}

// bluetoothDevices lists the paired devices, connected ones first. BlueZ also exports every
// device it has merely seen nearby.
func bluetoothDevices(h *Host) ([]Row, error) {
	objects, err := h.Objects(bluez)
	if err != nil {
		return nil, err
	}
	var rows []Row
	for _, interfaces := range objects {
		device := interfaces["org.bluez.Device1"]
		if paired, _ := device["Paired"].(bool); !paired {
			continue
		}
		connected, _ := device["Connected"].(bool)
		row := Row{"address": device["Address"], "name": device["Alias"], "connected": connected}
		if battery, ok := interfaces["org.bluez.Battery1"]["Percentage"]; ok {
			row["battery"] = battery
		}
		rows = append(rows, row)
	}
	slices.SortFunc(rows, func(a, b Row) int {
		if a["connected"] != b["connected"] {
			if a["connected"] == true {
				return -1
			}
			return 1
		}
		text := func(r Row, column string) string { s, _ := r[column].(string); return s }
		return cmp.Or(cmp.Compare(text(a, "name"), text(b, "name")), cmp.Compare(text(a, "address"), text(b, "address")))
	})
	return rows, nil
}
