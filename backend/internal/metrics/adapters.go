package metrics

import (
	"regexp"
	"slices"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "network.interfaces", On: networkManager, Key: "name",
		Columns: []Column{TextColumn("name"), TextColumn("kind"), TextColumn("state"), TextColumn("connection"), TextColumn("address"), TextColumn("hardware"), TextColumn("network").Optional()},
		Read:    interfaces,
	})
}

func interfaces(h *Host) ([]Row, error) {
	out, err := h.Command("nmcli", "-t", "-f", "GENERAL.DEVICE,GENERAL.TYPE,GENERAL.STATE,GENERAL.CONNECTION,GENERAL.HWADDR,IP4.ADDRESS", "device", "show")
	if err != nil {
		return nil, err
	}
	rows := adapters(out)
	nameDockerNetworks(h, rows)
	return rows, nil
}

// Docker calls the device of a network by the start of the network's id.
var dockerBridge = regexp.MustCompile(`^br-([0-9a-f]{12})$`)

// nameDockerNetworks adds what Docker calls the networks whose devices are named after an id. Its socket
// starts it when it is asked, so it is asked only while it runs. The address is given, as the user's
// settings can lead to the Docker of another machine.
func nameDockerNetworks(h *Host, rows []Row) {
	isDocker := func(row Row) bool { return dockerBridge.MatchString(row.Text("name")) }
	if !slices.ContainsFunc(rows, isDocker) {
		return
	}
	pid, _ := h.Text("/run/docker.pid")
	if pid = strings.TrimSpace(pid); pid == "" || !h.Exists("/proc/"+pid) {
		return
	}
	out, err := h.Command("docker", "-H", "unix:///run/docker.sock", "network", "ls", "--format", "{{.ID}} {{.Name}}")
	if err != nil {
		return // not everybody may ask it
	}
	names := map[string]string{}
	for l := range strings.Lines(out) {
		id, name, _ := strings.Cut(strings.TrimSpace(l), " ")
		names["br-"+id] = name
	}
	for _, row := range rows {
		if name := names[row.Text("name")]; name != "" {
			row["network"] = name
		}
	}
}

// What people call the kinds of network device that NetworkManager tells apart.
var adapterKinds = map[string]string{
	"ethernet": "Ethernet", "wifi": "Wi-Fi", "wifi-p2p": wifiDirect, "tun": "VPN", "wireguard": "WireGuard",
	"bridge": "Bridge", "loopback": "Loopback", "vlan": "VLAN", "bond": "Bond", "gsm": "Mobile broadband", "bt": "Bluetooth",
}

const wifiDirect = "Wi-Fi Direct"

// adapters reads what nmcli tells about each network device.
func adapters(out string) []Row {
	var rows []Row
	for block := range strings.SplitSeq(strings.TrimSpace(out), "\n\n") {
		row := Row{"name": "", "kind": "", "state": "", "connection": "", "address": "", "hardware": ""}
		for l := range strings.Lines(block) {
			field, value, _ := strings.Cut(strings.TrimSpace(l), ":")
			value = strings.ReplaceAll(value, `\:`, ":")
			switch {
			case field == "GENERAL.DEVICE":
				row["name"] = value
			case field == "GENERAL.TYPE":
				row["kind"] = adapterKinds[value]
				if row["kind"] == "" {
					row["kind"] = value
				}
			case field == "GENERAL.STATE": // 100 (connected)
				_, state, _ := strings.Cut(value, "(")
				row["state"] = strings.ReplaceAll(strings.Trim(state, "()"), " (externally", "")
			case field == "GENERAL.CONNECTION":
				row["connection"] = value
			case field == "GENERAL.HWADDR":
				row["hardware"] = value
			case strings.HasPrefix(field, "IP4.ADDRESS") && row["address"] == "":
				row["address"] = value
			}
		}
		// Every Wi-Fi card has a second device for this, which says nothing until something uses it.
		idle := row["kind"] == wifiDirect && row["state"] != "connected"
		if row["name"] != "" && row["name"] != "lo" && !idle {
			rows = append(rows, row)
		}
	}
	return rows
}
