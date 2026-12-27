package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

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
