package metrics

import (
	"cmp"
	"errors"
	"fmt"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const bluez = Service("org.bluez")

func init() {
	Register(Toggle{
		Name:  "bluetooth.powered",
		On:    bluez,
		Read:  bluetoothPowered,
		Write: func(h *Host, on bool) error { return h.Run("omarchy-bluetooth-power", onOff(on)) },
		Keep:  500,
	})
	Register(Table{
		Name: "bluetooth.devices",
		Columns: []Column{
			TextColumn("address"),
			TextColumn("name"),
			TextColumn("kind"),
			FlagColumn("connected"),
			NumberColumn("battery", Percent).Optional(),
		},
		Key:  "address",
		On:   bluez,
		Read: bluetoothDevices,
	})
	Register(Table{
		Name:    "bluetooth.nearby",
		Columns: []Column{TextColumn("address"), TextColumn("name"), TextColumn("kind")},
		Key:     "address",
		On:      bluez,
		Read:    bluetoothNearby,
	})
	// BlueZ looks for devices only while somebody who asked is still there, so this takes its time.
	Offer(Action{Name: "bluetooth.scan", Run: func(h *Host, _ Args) (string, error) {
		_, err := h.Do(Do{Name: "bluetoothctl", Args: []string{"--timeout", "12", "scan", "on"}, Within: 20 * time.Second})
		if err != nil {
			return "", err
		}
		devices, err := bluetoothNearby(h.Fresh())
		return heard(len(devices)), err
	}})
	opposite := map[string]string{"connect": "disconnect", "disconnect": "connect"}
	for _, verb := range []string{"pair", "connect", "disconnect", "forget"} {
		changes := func(h *Host, a Args) (Effect, error) {
			does := Effect{Of: bluetoothName(h, a)}
			if back := opposite[verb]; back != "" {
				does.Undo = Back("bluetooth."+back, a)
			}
			return does, nil
		}
		Offer(Action{Name: "bluetooth." + verb, Queue: "bluetooth", Takes: []Column{TextColumn("address")}, Changes: changes, Run: func(h *Host, a Args) (string, error) {
			_, err := h.Do(Do{Name: "omarchy-bluetooth-device", Args: []string{verb, a.Text("address")}, Within: time.Minute})
			if err != nil || h.Pretending() {
				return "", err
			}
			return "", bluetoothDid(h.Fresh(), verb, a.Text("address"))
		}})
	}
}

// bluetoothName is what the device with an address is called.
func bluetoothName(h *Host, a Args) string {
	known, _ := bluetoothDevices(h)
	near, _ := bluetoothNearby(h)
	return called(append(known, near...), "address", a.Text("address"))
}

// called is the name of the row with this key, or the key when there is none.
func called(rows []Row, column, key string) string {
	if name, _ := rowOf(rows, column, key)["name"].(string); name != "" {
		return name
	}
	return key
}

// bluetoothDid checks what the command does not say: it ends well either way.
func bluetoothDid(h *Host, verb, address string) error {
	devices, err := bluetoothDevices(h)
	if err != nil {
		return err
	}
	i := slices.IndexFunc(devices, func(r Row) bool { return r["address"] == address })
	connected := i >= 0 && devices[i]["connected"] == true
	switch {
	case verb == "pair" && i < 0:
		return errors.New("pairing failed. Make sure the device is in pairing mode")
	case (verb == "pair" || verb == "connect") && !connected:
		return errors.New("connecting failed. Make sure the device is turned on and nearby")
	case verb == "disconnect" && connected:
		return errors.New("the device is still connected")
	case verb == "forget" && i >= 0:
		return errors.New("the device is still paired")
	}
	return nil
}

func onOff(on bool) string {
	if on {
		return "on"
	}
	return "off"
}

// heard is what a scan says that found this many devices.
func heard(devices int) string {
	switch devices {
	case 0:
		return "Found nothing new. Is it in pairing mode?"
	case 1:
		return "Found one device. It stays in the list for 30 seconds."
	}
	return fmt.Sprintf("Found %d devices. They stay in the list for 30 seconds.", devices)
}

// bluetoothNearby lists what could be paired.
func bluetoothNearby(h *Host) ([]Row, error) {
	objects, err := h.Objects(bluez)
	if err != nil {
		return nil, err
	}
	return pairable(objects), nil
}

// pairable is the devices with a name that aren't paired. BlueZ drops the signals of all as a scan
// ends, but knows what it heard for 30 seconds more, in which it can still be paired. Only what is
// trusted, as after a pairing that failed, does it know for good: that has to be heard.
func pairable(objects Objects) []Row {
	var rows []Row
	for _, interfaces := range objects {
		device := interfaces["org.bluez.Device1"]
		paired, _ := device["Paired"].(bool)
		name, _ := device["Name"].(string)
		trusted, _ := device["Trusted"].(bool)
		if _, heard := device["RSSI"]; device == nil || paired || name == "" || trusted && !heard {
			continue
		}
		rows = append(rows, Row{"address": device["Address"], "name": name, "kind": bluetoothKind(device)})
	}
	sortRows(rows, "name", "address")
	return rows
}

// bluetoothKinds are words for what BlueZ says as the name of an icon. The words for what one types
// and points with are those of input.devices.
var bluetoothKinds = map[string]string{
	"audio-headphones": "Headphones", "audio-headset": "Headset", "audio-card": "Speaker", "multimedia-player": "Player",
	"input-keyboard": "Keyboard", "input-mouse": "Mouse", "input-tablet": "Tablet", "input-gaming": "Controller",
	"phone": "Phone", "computer": "Machine", "camera-photo": "Camera", "camera-video": "Camera", "video-display": "Display",
	"printer": "Printer", "scanner": "Scanner",
}

// bluetoothKind is what a device is, or "" when it doesn't say.
func bluetoothKind(device map[string]any) string {
	icon, _ := device["Icon"].(string)
	return bluetoothKinds[icon]
}

// sortRows orders rows by text columns.
func sortRows(rows []Row, columns ...string) {
	slices.SortFunc(rows, func(a, b Row) int {
		for _, column := range columns {
			x, _ := a[column].(string)
			y, _ := b[column].(string)
			if c := cmp.Or(cmp.Compare(strings.ToLower(x), strings.ToLower(y)), cmp.Compare(x, y)); c != 0 {
				return c
			}
		}
		return 0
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
		row := Row{"address": device["Address"], "name": device["Alias"], "kind": bluetoothKind(device), "connected": connected}
		if battery, ok := interfaces["org.bluez.Battery1"]["Percentage"]; ok {
			row["battery"] = battery
		}
		rows = append(rows, row)
	}
	sortRows(rows, "name", "address")
	slices.SortStableFunc(rows, func(a, b Row) int {
		switch {
		case a["connected"] == b["connected"]:
			return 0
		case a["connected"] == true:
			return -1
		}
		return 1
	})
	return rows, nil
}
