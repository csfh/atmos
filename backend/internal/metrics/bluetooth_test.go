package metrics

import (
	"os"
	"slices"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestAMachineWithoutBluetoothSaysSo(t *testing.T) {
	dir := t.TempDir()
	if err := os.MkdirAll(dir+"/dbus", 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(dir+"/dbus/org.bluez.json", []byte(`{"/org/bluez": {}}`), 0o600); err != nil {
		t.Fatal(err)
	}
	for _, m := range metric.All() {
		if m.Name == "bluetooth.powered" {
			if r, _ := m.Replay(metric.NewHost(dir, time.Now())); r.State != metric.Unavailable || r.Reason != "no Bluetooth adapter" {
				t.Errorf("got %+v", r)
			}
		}
	}
}

// A device that a scan has found can still be paired for a while after it.
func TestPairable(t *testing.T) {
	type device = map[string]any
	objects := metric.Objects{"/org/bluez/hci0": {"org.bluez.Adapter1": {"Powered": true}}}
	for name, about := range map[string]device{
		"Heard":             {"RSSI": int16(-60)},
		"Heard a while ago": {},
		"Failed to pair":    {"Trusted": true},
		"Failed, and back":  {"Trusted": true, "RSSI": int16(-40)},
		"Paired":            {"Paired": true, "RSSI": int16(-50)},
		"":                  {"RSSI": int16(-70)},
	} {
		about["Address"], about["Name"] = "of "+name, name
		objects["/org/bluez/hci0/dev_"+name] = map[string]map[string]any{"org.bluez.Device1": about}
	}
	var got []string
	for _, row := range pairable(objects) {
		got = append(got, row["name"].(string))
	}
	if want := []string{"Failed, and back", "Heard", "Heard a while ago"}; !slices.Equal(got, want) {
		t.Errorf("%q, not %q", got, want)
	}
}

// The switch of an agent is about the account that it is used with.
func TestBluetoothKind(t *testing.T) {
	for icon, want := range map[any]string{"audio-headset": "Headset", "unknown": "", nil: "", "network-wireless": ""} {
		if got := bluetoothKind(map[string]any{"Icon": icon}); got != want {
			t.Errorf("%v is %q, not %q", icon, got, want)
		}
	}
}
