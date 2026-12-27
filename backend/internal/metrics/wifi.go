package metrics

import (
	"cmp"
	"errors"
	"fmt"
	"maps"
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
					return "", About("password", err)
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
		return "", summon(h, "omarchy.wifiqr", "Wi-Fi QR")
	}})
	Offer(Action{Name: "network.wifi_forget", Takes: []Column{TextColumn("name")}, Changes: named(given("name")), Run: func(h *Host, a Args) (string, error) {
		return "", h.Run("omarchy-network-wifi", "forget", "--ssid", a.Text("name"))
	}})
}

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
		return wifi, Lacks("Wi-Fi adapter")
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
	known, err := savedNetworks(h)
	if err != nil {
		return nil, err
	}
	byName := map[string]Row{}
	for l := range strings.Lines(out) {
		f := terse(l)
		if len(f) != 4 || f[3] == "" {
			continue
		}
		signal, _ := strconv.ParseFloat(f[1], 64)
		row := Row{"name": f[3], "signal": signal, "secure": f[2] != "", "connected": f[0] == "*", "saved": known[f[3]]}
		if had := byName[f[3]]; had == nil || row["connected"] == true || had["connected"] != true && signal > had.Number("signal") {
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
			return r.Number("signal")
		}
		return cmp.Compare(rank(b), rank(a))
	})
	return rows, nil
}

// savedNetworks are those that this machine connects to by itself, by name.
func savedNetworks(h *Host) (map[string]bool, error) {
	out, err := h.Command("nmcli", "-t", "-f", "TYPE,NAME", "connection", "show")
	saved := map[string]bool{}
	for l := range strings.Lines(out) {
		if f := terse(l); len(f) == 2 && f[0] == "802-11-wireless" {
			saved[f[1]] = true
		}
	}
	return saved, err
}

// wifiKey is what a password can be given as in its place.
var wifiKey = regexp.MustCompile(`^[0-9a-fA-F]{64}$`)

// wifiPassword says what is wrong with a password that no network can have.
func wifiPassword(password string) error {
	if n := utf8.RuneCountInString(password); n < 8 || n > 63 && !wifiKey.MatchString(password) {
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
		return About("password", errors.New("the password is incorrect"))
	case has("secrets"):
		return errors.New("the saved password is incorrect. Forget this network, then connect to it again")
	case has("requires credentials"):
		return About("password", errors.New("a password is required for this network"))
	case has("could not be found"):
		return About("name", fmt.Errorf("no network called %s is in range", name))
	case has("timed out", "timeout expired", "did not answer", "took too long"):
		return errors.New("the network didn't respond. It may be too far away")
	}
	return err
}
