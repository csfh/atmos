package metrics

import (
	"fmt"
	"net"
	"path"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "network.interfaces", On: networkManager, Key: "name",
		Columns: []Column{TextColumn("name"), TextColumn("kind"), TextColumn("state"), TextColumn("connection"), TextColumn("address"), TextColumn("hardware"), TextColumn("network").Optional()},
		Read:    interfaces,
	})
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
	Register(Text{
		Name: "network.dns_servers", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			out, err := h.Command("resolvectl", "dns")
			var servers []string
			for l := range strings.Lines(out) {
				list := l // a line that goes on from the one before
				if !strings.HasPrefix(l, " ") {
					_, list, _ = strings.Cut(l, ":")
				}
				for _, server := range strings.Fields(list) {
					server, _, _ = strings.Cut(server, "#")
					if net.ParseIP(server) != nil && !slices.Contains(servers, server) {
						servers = append(servers, server)
					}
				}
			}
			if err == nil && len(servers) == 0 {
				err = Absent("no DNS server")
			}
			return strings.Join(servers, ", "), err
		},
	})
	Register(Choice{
		Name: "network.dns", On: Every(5 * time.Second), Keep: NoHistory,
		Find: func(h *Host) ([]Option, error) {
			options := []Option{opt("DHCP", "From the network"), opt("Cloudflare", "Cloudflare"), opt("Google", "Google"), opt("AliDNS", "AliDNS")}
			if now, err := line(h, "omarchy-dns"); err != nil {
				return nil, err
			} else if now == "Custom" {
				options = append(options, opt("Custom", "Custom"))
			}
			return options, nil
		},
		Read: func(h *Host) (string, error) { return line(h, "omarchy-dns") },
		Write: func(h *Host, provider string) error {
			_, err := h.Do(Do{Name: "omarchy-dns", Args: []string{provider}, Within: 3 * time.Minute}) // asks for the password itself
			return err
		},
	})
	Register(Timeseries{
		Name: "network.received", Unit: BytesPerSecond, Every: polled, Read: Rate(traffic(0)),
		Keep: Record(10*time.Second, 24*time.Hour).ThenAverage(5*time.Minute, 30*24*time.Hour),
	})
	Register(Timeseries{
		Name: "network.sent", Unit: BytesPerSecond, Every: polled, Read: Rate(traffic(8)),
		Keep: Record(10*time.Second, 24*time.Hour).ThenAverage(5*time.Minute, 30*24*time.Hour),
	})
	Offer(Action{Name: "network.speed_test", Run: speedTest})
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
	isDocker := func(row Row) bool { return dockerBridge.MatchString(row["name"].(string)) }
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
		if name := names[row["name"].(string)]; name != "" {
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

// traffic reads a column of /proc/net/dev for real network adapters. What goes through a VPN or a
// bridge also goes through one of them, and would count twice.
func traffic(column int) func(*Host) (map[string]float64, error) {
	return func(h *Host) (map[string]float64, error) {
		text, err := h.File("/proc/net/dev")
		if err != nil {
			return nil, err
		}
		total := 0.0
		for l := range strings.Lines(string(text)) {
			name, numbers, ok := strings.Cut(l, ":")
			name = strings.TrimSpace(name)
			fields := strings.Fields(numbers)
			if !ok || len(fields) <= column || !h.Exists(path.Join("/sys/class/net", name, "device")) {
				continue
			}
			v, err := strconv.ParseFloat(fields[column], 64)
			if err != nil {
				return nil, fmt.Errorf("/proc/net/dev: %w", err)
			}
			total += v
		}
		return map[string]float64{"": total}, nil
	}
}

var megabits = regexp.MustCompile(`(\d+(?:\.\d+)?)`)

func speedTest(h *Host, _ Args) (string, error) {
	said := [2]string{}
	for i, way := range []string{"down", "up"} {
		out, err := h.Do(Do{Name: "omarchy-network-speedtest", Args: []string{way}, Within: time.Minute})
		if err != nil {
			return "", err
		}
		// It prints how fast it is as it goes, so the last number is the result.
		all := megabits.FindAllString(out, -1)
		if len(all) == 0 {
			return "", fmt.Errorf("the speed test returned no result")
		}
		v, _ := strconv.ParseFloat(all[len(all)-1], 64)
		said[i] = fmt.Sprintf("%.0f Mbit/s", v)
	}
	return said[0] + " down, " + said[1] + " up", nil
}
