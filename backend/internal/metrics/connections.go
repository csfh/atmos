package metrics

import (
	"cmp"
	"fmt"
	"regexp"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	controls{table: "network.controls", action: "network.set_control", every: 5 * time.Second, read: connectionControls}.offer()
	secure := dropIn{file: "systemd/resolved.conf", section: "Resolve", key: "DNSOverTLS", then: "systemctl reload-or-restart systemd-resolved"}
	Register(Choice{
		Name: "network.dns_over_tls", On: Every(5 * time.Second), Keep: NoHistory, Others: true,
		Find: always("no", "Off", "opportunistic", "When the server has it", "yes", "Always"),
		Read: func(h *Host) (string, error) {
			out, err := h.Command("resolvectl", "dnsovertls")
			if err != nil {
				return "", err
			}
			for l := range strings.Lines(out) {
				if mode, ok := strings.CutPrefix(strings.TrimSpace(l), "Global:"); ok {
					return strings.TrimSpace(mode), nil
				}
			}
			return "", fmt.Errorf("resolvectl doesn't say whether DNS is encrypted")
		},
		Write: secure.write,
	})
	Register(Text{Name: "network.link", On: Every(10 * time.Second), Keep: NoHistory, Read: linkSpeed})
}

// connectionControls are those of the networks in use. NetworkManager keeps them for each network.
func connectionControls(h *Host) ([]control, error) {
	said, err := h.Command("nmcli", "-t", "-f", "UUID,TYPE,DEVICE,NAME", "connection", "show", "--active")
	if err != nil {
		return nil, err
	}
	var out []control
	for l := range strings.Lines(said) {
		f := strings.SplitN(strings.TrimRight(l, "\n"), ":", 4) // only the name can have a colon
		if len(f) < 4 {
			continue
		}
		id, kind, device, title := f[0], f[1], f[2], strings.ReplaceAll(f[3], `\:`, ":")
		var own string
		switch kind {
		case "802-3-ethernet":
			own = "802-3-ethernet.wake-on-lan"
		case "802-11-wireless":
			own = "802-11-wireless.band"
		default:
			continue
		}
		said, err := h.Command("nmcli", "-g", "connection.metered,ipv6.ip6-privacy,"+own, "connection", "show", "uuid", id)
		if err != nil {
			continue // it went meanwhile
		}
		values := strings.Split(strings.TrimRight(said, "\n"), "\n")
		if len(values) < 3 {
			values = append(values, make([]string, 3-len(values))...)
		}
		add := func(name, label, about, property, now string, all []Option) {
			first, _, _ := strings.Cut(strings.TrimSpace(now), " ") // such as "2 (enabled)"
			out = append(out, control{
				device: id, title: title, name: name, label: label, about: about, now: first, options: withOption(all, first, first),
				write: func(h *Host, to string) error {
					if to == anyBand {
						to = ""
					}
					if err := asking(h, "nmcli", "connection", "modify", "uuid", id, property, to); err != nil {
						return err
					}
					// Without a break in the connection. What can't be changed so counts the next time.
					_ = h.Run("nmcli", "device", "reapply", device)
					return nil
				},
			})
		}
		add("metered", "Metered", "Programs may wait with downloads where data costs money.", "connection.metered",
			values[0], options("unknown", "Automatic", "yes", "Yes", "no", "No"))
		add("private_address", "Private IPv6 address", "A new address now and then, so that websites can't follow you.", "ipv6.ip6-privacy",
			values[1], options("-1", "Automatic", "0", "Off", "2", "On"))
		if kind == "802-3-ethernet" {
			add("wake", "Wake over the network", "By another machine. Changes apply when you connect again.", own,
				values[2], options("default", "Automatic", "magic", "On", "ignore", "Leave as it is"))
		} else {
			add("band", "Wi-Fi band", "The network has to have it. Changes apply when you connect again.", own,
				cmp.Or(strings.TrimSpace(values[2]), anyBand), options(anyBand, "Automatic", "bg", "2.4 GHz", "a", "5 GHz", "6GHz", "6 GHz"))
		}
	}
	if len(out) == 0 {
		return nil, Absent("not connected to a network")
	}
	return out, nil
}

const anyBand = "any"

var linkMode = regexp.MustCompile(`(\d+)base`)

// linkSpeed is that of the cable in use, and what keeps it from being faster.
func linkSpeed(h *Host) (string, error) {
	names, _ := h.List("/sys/class/net")
	for _, name := range names {
		folder := "/sys/class/net/" + name
		if state, _ := trimmed(h, folder+"/operstate"); state != "up" || h.Exists(folder+"/wireless") || !h.Exists(folder+"/device") {
			continue
		}
		speed, err := firstNumber(h, folder+"/speed")
		if err != nil || speed <= 0 {
			continue
		}
		text := wired(speed)
		if !h.Has("ethtool") {
			return text, nil
		}
		said, err := h.Command("ethtool", name)
		if err != nil {
			return text, nil
		}
		most := map[string]float64{}
		part := ""
		for l := range strings.Lines(said) {
			if head, _, ok := strings.Cut(strings.TrimSpace(l), ":"); ok {
				part = head
			}
			for _, m := range linkMode.FindAllStringSubmatch(l, -1) {
				v, _ := strconv.ParseFloat(m[1], 64)
				most[part] = max(most[part], v)
			}
		}
		here, there := most["Supported link modes"], most["Link partner advertised link modes"]
		switch {
		case here <= speed:
		case there > 0 && there <= speed:
			text += fmt.Sprintf(" (up to %s, but not at the other end)", wired(here))
		default:
			text += fmt.Sprintf(" (up to %s, so check the cable)", wired(here))
		}
		return text, nil
	}
	return "", Absent("no network cable")
}

func wired(v float64) string {
	if v >= 1000 {
		return luaValue(v/1000) + " Gb/s"
	}
	return luaValue(v) + " Mb/s"
}
