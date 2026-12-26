package metrics

import (
	"errors"
	"fmt"
	"maps"
	"net"
	"path"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"
	"unicode/utf8"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Toggle{
		Name: "network.wifi", On: networkManager, Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			wifi, err := wifiStatus(h)
			return wifi.on, err
		},
		Write: func(h *Host, on bool) error { return h.Run("omarchy-network-wifi", onOff(on)) },
	})
	Register(Text{
		Name: "network.wifi_name", On: networkManager, Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			wifi, err := wifiStatus(h)
			if err == nil && !wifi.connected {
				err = Absent("not connected")
			}
			return wifi.name, err
		},
	})
	Register(Table{
		Name: "network.wifi_networks", On: Every(5 * time.Second), Key: "name",
		Columns: []Column{
			TextColumn("name"), NumberColumn("signal", Percent), FlagColumn("secure"), FlagColumn("connected"), FlagColumn("saved"),
		},
		Read: wifiNetworks,
	})
	Offer(Action{Name: "network.wifi_scan", Run: func(h *Host, _ Args) (string, error) {
		_, err := h.Do(Do{Name: "omarchy-network-wifi", Args: []string{"scan", "--json"}, Within: 30 * time.Second})
		if err != nil {
			return "", err
		}
		networks, err := wifiNetworks(h.Fresh())
		return inReach(len(networks)), err
	}})
	Offer(Action{
		Name:  "network.wifi_join",
		Takes: []Column{TextColumn("name"), TextColumn("password").Optional()},
		// The password isn't for the disk.
		Changes: func(_ *Host, a Args) (Effect, error) { return Effect{Of: a.Text("name"), Secret: true}, nil },
		Run: func(h *Host, a Args) (string, error) {
			name, password := a.Text("name"), a.Text("password")
			d := Do{Name: "omarchy-network-wifi", Args: []string{"connect"}, Within: time.Minute}
			// One that hides its name is only found when it is asked for by name.
			if seen, err := wifiNetworks(h.Fresh()); err == nil && !slices.ContainsFunc(seen, func(r Row) bool { return r["name"] == name }) {
				d.Args = append(d.Args, "--hidden")
			}
			if password != "" { // else it is saved, or open
				if err := wifiPassword(password); err != nil {
					return "", err
				}
				d.Args, d.Input = append(d.Args, "--password-stdin"), password+"\n"
			}
			d.Args = append(d.Args, "--", name)
			_, err := h.Do(d)
			return "", notJoined(err, name, password != "")
		},
	})
	Offer(Action{Name: "network.wifi_leave", Run: func(h *Host, _ Args) (string, error) {
		return "", h.Run("omarchy-network-wifi", "disconnect")
	}})
	// Omarchy shows the code of the one in use, for a phone to join it, and its password only when asked.
	Offer(Action{Name: "network.wifi_share", Run: func(h *Host, _ Args) (string, error) {
		said, err := h.Do(Do{Name: "omarchy-shell", Args: []string{"shell", "summon", "omarchy.wifiqr"}})
		if err != nil {
			return "", err
		}
		return "", summoned(said, "Wi-Fi QR")
	}})
	Offer(Action{Name: "network.wifi_forget", Takes: []Column{TextColumn("name")}, Changes: named(given("name")), Run: func(h *Host, a Args) (string, error) {
		return "", h.Run("omarchy-network-wifi", "forget", "--ssid", a.Text("name"))
	}})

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
	// Tailscale tells nobody when it is switched.
	Register(Table{
		Name: "network.vpns", On: Every(5 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("name"), TextColumn("kind"), FlagColumn("on"), TextColumn("needs").Optional()},
		Read:    vpns,
	})
	Offer(Action{Name: "network.vpn", Takes: []Column{TextColumn("id"), FlagColumn("on")}, Table: "network.vpns", Changes: flips("network.vpn", "id", "on", vpns), Run: switchVPN})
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

// wifiState is whether Wi-Fi is on, and the name of the network that it is connected to.
type wifiState struct {
	on, connected bool
	name          string
}

func inReach(networks int) string {
	switch networks {
	case 0:
		return "No networks are in range."
	case 1:
		return "One network is in range."
	}
	return fmt.Sprintf("%d networks are in range.", networks)
}

// wifiStatus asks NetworkManager itself, which also tells when it changes. The programs that do so for
// people start several others each time.
func wifiStatus(h *Host) (wifiState, error) {
	const (
		ofWifi    = 2.0   // of DeviceType
		activated = 100.0 // of State
	)
	objects, err := h.ObjectsAt(networkManager, "/org/freedesktop")
	if err != nil {
		return wifiState{}, err
	}
	name := func(interfaces map[string]map[string]any, of, property string) any {
		return interfaces[string(networkManager)+of][property]
	}
	on, _ := name(objects["/org/freedesktop/NetworkManager"], "", "WirelessEnabled").(bool)
	wifi, available := wifiState{on: on}, false
	for _, path := range slices.Sorted(maps.Keys(objects)) {
		device := objects[path]
		if name(device, ".Device", "DeviceType") != ofWifi {
			continue
		}
		available = true
		if name(device, ".Device", "State") != activated || wifi.connected {
			continue
		}
		wifi.connected = true
		point, _ := name(device, ".Device.Wireless", "ActiveAccessPoint").(string)
		// Any bytes can be a name. Nearly all are text.
		switch ssid := name(objects[point], ".AccessPoint", "Ssid").(type) {
		case []byte:
			wifi.name = strings.ToValidUTF8(string(ssid), "\uFFFD")
		case string: // out of a fixture
			wifi.name = ssid
		}
	}
	if !available {
		return wifi, Absent("no Wi-Fi adapter")
	}
	return wifi, nil
}

// wifiNetworks lists networks by name: the one in use, then by strength. Several access points of
// one network are one row.
func wifiNetworks(h *Host) ([]Row, error) {
	if wifi, err := wifiStatus(h); err != nil {
		return nil, err
	} else if !wifi.on {
		return nil, Absent("Wi-Fi is off")
	}
	out, err := h.Command("nmcli", "-t", "-f", "IN-USE,SIGNAL,SECURITY,SSID", "device", "wifi", "list", "--rescan", "no")
	if err != nil {
		return nil, err
	}
	saved, err := h.Command("nmcli", "-t", "-f", "TYPE,NAME", "connection", "show")
	if err != nil {
		return nil, err
	}
	known := map[string]bool{}
	for l := range strings.Lines(saved) {
		if f := terse(l); len(f) == 2 && f[0] == "802-11-wireless" {
			known[f[1]] = true
		}
	}
	byName := map[string]Row{}
	for l := range strings.Lines(out) {
		f := terse(l)
		if len(f) != 4 || f[3] == "" {
			continue
		}
		signal, _ := strconv.ParseFloat(f[1], 64)
		row := Row{"name": f[3], "signal": signal, "secure": f[2] != "", "connected": f[0] == "*", "saved": known[f[3]]}
		if had := byName[f[3]]; had == nil || row["connected"] == true || had["connected"] != true && signal > had["signal"].(float64) {
			byName[f[3]] = row
		}
	}
	var rows []Row
	for _, row := range byName {
		rows = append(rows, row)
	}
	sortRows(rows, "name")
	slices.SortStableFunc(rows, func(a, b Row) int {
		rank := func(r Row) float64 {
			if r["connected"] == true {
				return 1000
			}
			return r["signal"].(float64)
		}
		return int(rank(b) - rank(a))
	})
	return rows, nil
}

// wifiPassword says what is wrong with a password that no network can have.
func wifiPassword(password string) error {
	if n := utf8.RuneCountInString(password); n < 8 || n > 64 {
		return errors.New("the password must be 8 to 63 characters long")
	}
	if strings.TrimSpace(password) != password {
		return errors.New("the password can't begin or end with a space")
	}
	return nil
}

// notJoined says plainly why a network was not joined, which NetworkManager tells in its own words.
func notJoined(err error, name string, typed bool) error {
	if err == nil {
		return nil
	}
	has := func(parts ...string) bool { return says(err, parts...) }
	switch {
	case has("secrets") && typed:
		return errors.New("the password is incorrect")
	case has("secrets"):
		return errors.New("the saved password is incorrect. Forget this network, then connect to it again")
	case has("requires credentials"):
		return errors.New("a password is required for this network")
	case has("could not be found"):
		return fmt.Errorf("no network called %s is in range", name)
	case has("timed out", "timeout expired", "did not answer", "took too long"):
		return errors.New("the network didn't respond. It may be too far away")
	}
	return err
}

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

// switchVPN connects a VPN, or ends that. What has to be typed for it is asked in a terminal window: atmosd has
// none, and there may be no other program that would ask.
func switchVPN(h *Host, a Args) (string, error) {
	const goesOn = "Continue in the terminal window that opens."
	id, on := a.Text("id"), a.Flag("on")
	verb := map[bool]string{true: "up", false: "down"}[on]
	if id == "tailscale" {
		state, err := tailscaleState(h)
		if on && err != nil && tailscaleStopped(h) {
			if err := asking(h, "systemctl", "start", tailscaled); err != nil {
				return "", err
			}
			state, _ = tailscaleState(h.Fresh())
		}
		switch {
		case on && state == "NeedsLogin":
			// It would wait for somebody to open the address that it prints.
			return goesOn, inTerminal(h, "sudo tailscale up")
		case on && state == "NeedsMachineAuth":
			return "", errors.New("this machine has to be approved first, in the admin console of Tailscale")
		}
		_, err = h.Do(Do{Name: "tailscale", Args: []string{verb}, Within: 30 * time.Second})
		if err != nil && says(err, "access denied", "operator=", "sudo tailscale") {
			// Only the administrator may, unless Omarchy set it up.
			err = h.Admin("tailscale", verb)
		}
		return "", err
	}
	_, err := h.Do(Do{Name: "nmcli", Args: []string{"connection", verb, "uuid", id}, Within: time.Minute})
	// It becomes part of a command line.
	if on && err != nil && says(err, "secrets") && uuid.MatchString(id) {
		return goesOn, inTerminal(h, "nmcli --ask connection up uuid "+id)
	}
	return "", notSwitched(err, on)
}

var uuid = regexp.MustCompile(`^[0-9a-fA-F]+(-[0-9a-fA-F]+)*$`)

// notSwitched words what NetworkManager says of a VPN for people.
func notSwitched(err error, on bool) error {
	switch {
	case err == nil, !on && says(err, "not an active connection", "no active connection"):
		return nil
	case says(err, "was not installed", "failed to find vpn plugin"):
		return errors.New("the NetworkManager plugin for this kind of VPN is not installed")
	case says(err, "base network connection", "base connection", "base device"):
		return errors.New("a VPN needs a network connection. Connect to a network first")
	case on && says(err, "timed out", "timeout expired", "did not answer", "did not start in time"):
		return errors.New("the VPN server didn't respond")
	case says(err, "invalid configuration"):
		return errors.New("the settings of this VPN are not valid")
	case says(err, "stopped unexpectedly", "failed to start"):
		return errors.New("the VPN program stopped. Its settings may be wrong")
	}
	return err
}

// says is whether any of these parts is in an error, in small letters.
func says(err error, parts ...string) bool {
	said := strings.ToLower(err.Error())
	return slices.ContainsFunc(parts, func(part string) bool { return strings.Contains(said, part) })
}

func tailscaleState(h *Host) (string, error) {
	var tailscale struct{ BackendState string }
	err := askJSON(h, &tailscale, "tailscale", "status", "--json", "--peers=false")
	return tailscale.BackendState, err
}

const tailscaled = "tailscaled.service"

// tailscaleStopped is whether it says nothing because its service isn't running.
func tailscaleStopped(h *Host) bool {
	state, err := unitProperty(h, tailscaled, "ActiveState")
	return err == nil && state != "active"
}

func vpns(h *Host) ([]Row, error) {
	out, err := h.Command("nmcli", "-t", "-f", "UUID,NAME,TYPE,ACTIVE", "connection", "show")
	if err != nil {
		return nil, err
	}
	var rows []Row
	for l := range strings.Lines(out) {
		if f := terse(l); len(f) == 4 && (f[2] == "vpn" || f[2] == "wireguard") {
			kind := map[string]string{"vpn": "VPN", "wireguard": "WireGuard"}[f[2]]
			rows = append(rows, Row{"id": f[0], "name": f[1], "kind": kind, "on": f[3] == "yes"})
		}
	}
	if state, err := tailscaleState(h); err == nil || h.Has("tailscale") {
		row := Row{"id": "tailscale", "name": "Tailscale", "kind": "Tailscale", "on": state == "Running"}
		needs := map[string]string{"NeedsLogin": "Not signed in", "NeedsMachineAuth": "Not approved yet"}[state]
		if err != nil && tailscaleStopped(h) {
			needs = "Not running"
		}
		if needs != "" {
			row["needs"] = needs
		}
		rows = append(rows, row)
	}
	sortRows(rows, "name", "id")
	return rows, nil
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
