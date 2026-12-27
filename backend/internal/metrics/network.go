package metrics

import (
	"fmt"
	"path"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Text{
		Name: "network.connection", On: routes, Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			device, err := networkField(h, "dev")
			if err != nil {
				return "", err
			}
			return connection(h, device), nil
		},
	})
	Register(Text{
		Name: "network.address", On: routes, Keep: NoHistory,
		Read: func(h *Host) (string, error) { return networkField(h, "prefsrc") },
	})
	Register(Text{
		Name: "network.gateway", On: routes, Keep: NoHistory,
		Read: func(h *Host) (string, error) { return networkField(h, "gateway") },
	})
}

const networkManager = Service("org.freedesktop.NetworkManager")

// routes is when to look for the way out to the internet: whenever the kernel tells of a change to
// anything that it goes by.
var routes = Told(polled, func(line string) bool { return line != "" }, "ip", "-o", "monitor", "link", "address", "route", "rule")

// terse splits a line of `nmcli -t`, which writes a colon inside a field as \:.
func terse(line string) []string {
	var out []string
	var field strings.Builder
	line = strings.TrimRight(line, "\n")
	for i := 0; i < len(line); i++ {
		switch {
		case line[i] == '\\' && i+1 < len(line):
			i++
			field.WriteByte(line[i])
		case line[i] == ':':
			out = append(out, field.String())
			field.Reset()
		default:
			field.WriteByte(line[i])
		}
	}
	return append(out, field.String())
}

// networkField is from the way out to the internet. Finding it sends nothing.
func networkField(h *Host, field string) (string, error) {
	var routes []map[string]any
	if err := askJSON(h, &routes, "ip", "-j", "route", "get", "1.1.1.1"); err != nil {
		return "", Absent("not connected")
	}
	if len(routes) > 0 {
		if value, _ := routes[0][field].(string); value != "" {
			return value, nil
		}
	}
	return "", Absent("not connected")
}

// What the kernel calls the kinds of network device. It has no word for Ethernet and for most VPNs.
var deviceKinds = map[string]string{
	"wlan": "Wi-Fi", "wwan": "Mobile broadband", "wireguard": "WireGuard",
	"bridge": "Bridge", "vlan": "VLAN", "bond": "Bond", "bluetooth": "Bluetooth",
}

// connection is what a network device connects by. For a cable that is also the speed that both ends
// agreed on, which is lower than expected with a bad one.
func connection(h *Host, device string) string {
	dir := path.Join("/sys/class/net", device)
	about, _ := h.Text(path.Join(dir, "uevent"))
	for l := range strings.Lines(about) {
		if kind, ok := strings.CutPrefix(strings.TrimSpace(l), "DEVTYPE="); ok && deviceKinds[kind] != "" {
			return deviceKinds[kind]
		}
	}
	switch {
	case h.Exists(path.Join(dir, "tun_flags")):
		return "VPN"
	case !h.Exists(path.Join(dir, "device")):
		return device
	}
	said, _ := h.Text(path.Join(dir, "speed")) // -1 if it isn't known
	speed, _ := strconv.Atoi(strings.TrimSpace(said))
	switch {
	case speed <= 0:
		return "Ethernet"
	case speed < 1000:
		return fmt.Sprintf("Ethernet · %d Mbit/s", speed)
	}
	return fmt.Sprintf("Ethernet · %s Gbit/s", strconv.FormatFloat(float64(speed)/1000, 'f', -1, 64))
}
