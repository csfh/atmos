package metrics

import (
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"slices"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestAdaptersAreCalledWhatPeopleCallThem(t *testing.T) {
	told := func(out string) (all []string) {
		for _, row := range adapters(out) {
			all = append(all, row["kind"].(string)+" "+row["name"].(string)+" "+row["state"].(string))
		}
		return all
	}
	device := func(name, kind, state string) string {
		return "GENERAL.DEVICE:" + name + "\nGENERAL.TYPE:" + kind + "\nGENERAL.STATE:" + state + "\nGENERAL.CONNECTION:\nGENERAL.HWADDR:\n\n"
	}
	wifi := device("wlan0", "wifi", "20 (unavailable)")
	for _, state := range []string{"20 (unavailable)", "30 (disconnected)", "10 (unmanaged)"} {
		if got := told(wifi + device("p2p-dev-wlan0", "wifi-p2p", state)); !slices.Equal(got, []string{"Wi-Fi wlan0 unavailable"}) {
			t.Errorf("%s: %q", state, got)
		}
	}
	got := told(device("p2p-wlan0-0", "wifi-p2p", "100 (connected)") + device("cdc-wdm0", "gsm", "30 (disconnected)") + device("odd0", "macsec", "100 (connected)"))
	want := []string{"Wi-Fi Direct p2p-wlan0-0 connected", "Mobile broadband cdc-wdm0 disconnected", "macsec odd0 connected"}
	if !slices.Equal(got, want) {
		t.Errorf("got %q, want %q", got, want)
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

// A connection is named after what it goes through, and one by cable tells how fast it is.
func TestConnection(t *testing.T) {
	for want, files := range map[string]map[string]string{
		"Wi-Fi":                 {"uevent": "DEVTYPE=wlan\nINTERFACE=net0\n", "device/uevent": ""},
		"Ethernet · 1 Gbit/s":   {"uevent": "INTERFACE=net0\n", "device/uevent": "", "speed": "1000\n"},
		"Ethernet · 2.5 Gbit/s": {"uevent": "INTERFACE=net0\n", "device/uevent": "", "speed": "2500\n"},
		"Ethernet · 100 Mbit/s": {"uevent": "INTERFACE=net0\n", "device/uevent": "", "speed": "100\n"},
		"Ethernet":              {"uevent": "INTERFACE=net0\n", "device/uevent": "", "speed": "-1\n"},
		"VPN":                   {"uevent": "INTERFACE=net0\n", "tun_flags": "0x1001\n", "speed": "-1\n"},
		"Bridge":                {"uevent": "DEVTYPE=bridge\nINTERFACE=net0\n", "speed": "10000\n"},
		"net0":                  {"uevent": "INTERFACE=net0\n"},
	} {
		root := t.TempDir()
		for name, text := range files {
			file := filepath.Join(root, "sys/class/net/net0", name)
			if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		if got := connection(metric.NewHost(root, time.Now()), "net0"); got != want {
			t.Errorf("%q instead of %q", got, want)
		}
	}
}

// Docker is asked for the names of its networks only while it runs, as asking would start it.
func TestDockerNetworksHaveTheirNames(t *testing.T) {
	root := machine(t, "before")
	write := func(name, text string) {
		t.Helper()
		file := filepath.Join(root, name)
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	device := func(name string) string {
		return "GENERAL.DEVICE:" + name + "\nGENERAL.TYPE:bridge\nGENERAL.STATE:100 (connected (externally))\nGENERAL.CONNECTION:" + name + "\n\n"
	}
	write("commands/nmcli -t -f GENERAL.DEVICE,GENERAL.TYPE,GENERAL.STATE,GENERAL.CONNECTION,GENERAL.HWADDR,IP4.ADDRESS device show",
		device("br-18b85740fde2")+device("br-9ad9e8b7f2eb")+device("docker0"))
	write("commands/docker -H unix:___run_docker.sock network ls --format {{.ID}} {{.Name}}",
		"ffefbb8d9200 bridge\n18b85740fde2 shop_default\n")
	names := func() (all []any) {
		rows, err := interfaces(metric.NewHost(root, time.Now()))
		if err != nil {
			t.Fatal(err)
		}
		for _, row := range rows {
			all = append(all, row["network"])
		}
		return all
	}
	if got := names(); !slices.Equal(got, []any{nil, nil, nil}) {
		t.Errorf("not running: %v", got)
	}
	write("run/docker.pid", "4242\n")
	if got := names(); !slices.Equal(got, []any{nil, nil, nil}) {
		t.Errorf("ended without a trace: %v", got)
	}
	write("run/docker.pid", "77\n")
	if got := names(); !slices.Equal(got, []any{"shop_default", nil, nil}) {
		t.Errorf("running: %v", got)
	}
}
