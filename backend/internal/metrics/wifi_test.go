package metrics

import (
	"encoding/json"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestInReach(t *testing.T) {
	for networks, want := range []string{"No networks are in range.", "One network is in range.", "2 networks are in range."} {
		if got := inReach(networks); got != want {
			t.Errorf("%d: %q, not %q", networks, got, want)
		}
	}
}

// What NetworkManager says, as omarchy-network-wifi passes it on, is told in plain words.
func TestWhyANetworkWasNotJoined(t *testing.T) {
	for _, c := range []struct {
		said, want string
		typed      bool
	}{
		{"Connection activation failed: Secrets were required, but not provided", "the password is incorrect", true},
		{"Connection activation failed: No valid secrets", "the saved password is incorrect. Forget this network, then connect to it again", false},
		{"Connection activation failed: The Wi-Fi network could not be found", "no network called Attic is in range", true},
		{"Timeout expired (28 seconds)", "the network didn't respond. It may be too far away", true},
		{"omarchy-network-wifi: network 'Attic' requires credentials (pass --password-stdin or --identity)", "a password is required for this network", false},
		{"omarchy-network-wifi: no Wi-Fi interface found", "omarchy-network-wifi: no Wi-Fi interface found", true},
	} {
		if got := notJoined(errors.New(c.said), "Attic", c.typed); got.Error() != c.want {
			t.Errorf("%q is told as %q, not %q", c.said, got, c.want)
		}
	}
	if notJoined(nil, "Attic", true) != nil {
		t.Error("a network that was joined has a problem")
	}
	for password, fine := range map[string]bool{"1234567": false, "12345678": true, " 12345678": false, strings.Repeat("a", 64): true, strings.Repeat("a", 65): false, "åååååååå": true} {
		if (wifiPassword(password) == nil) != fine {
			t.Errorf("%q: %v", password, wifiPassword(password))
		}
	}
}

// The first connected one of the Wi-Fi adapters is the one that counts.
func TestWifiStatus(t *testing.T) {
	const at, manager = "/org/freedesktop/NetworkManager", "org.freedesktop.NetworkManager"
	type properties = map[string]any
	adapter := func(state int, point string) map[string]properties {
		return map[string]properties{manager + ".Device": {"DeviceType": 2, "State": state}, manager + ".Device.Wireless": {"ActiveAccessPoint": point}}
	}
	status := func(on bool, devices ...map[string]properties) (string, error) {
		all := map[string]map[string]properties{
			at:                    {manager: {"WirelessEnabled": on}},
			at + "/Devices/1":     {manager + ".Device": {"DeviceType": 1, "State": 100}},
			at + "/AccessPoint/7": {manager + ".AccessPoint": {"Ssid": "Attic"}},
		}
		for i, device := range devices {
			all[fmt.Sprint(at, "/Devices/", i+2)] = device
		}
		text, err := json.Marshal(all)
		if err != nil {
			t.Fatal(err)
		}
		root := t.TempDir()
		if err := os.MkdirAll(filepath.Join(root, "dbus"), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(filepath.Join(root, "dbus", manager+".json"), text, 0o644); err != nil {
			t.Fatal(err)
		}
		wifi, err := wifiStatus(metric.NewHost(root, time.Now()))
		return fmt.Sprint(wifi.on, " ", wifi.connected, " ", wifi.name), err
	}
	for want, devices := range map[string][]map[string]properties{
		"true true Attic": {adapter(30, "/"), adapter(100, at+"/AccessPoint/7")},
		"true false ":     {adapter(30, "/")},
		"true true ":      {adapter(100, at+"/AccessPoint/9")}, // gone since
	} {
		if got, err := status(true, devices...); got != want || err != nil {
			t.Errorf("%q and %v, not %q", got, err, want)
		}
	}
	if got, err := status(false, adapter(20, "/")); got != "false false " || err != nil {
		t.Errorf("off: %q, %v", got, err)
	}
	if _, err := status(true); err == nil || err.Error() != "no Wi-Fi adapter" {
		t.Errorf("without an adapter: %v", err)
	}
}
