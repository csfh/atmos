package metrics

import (
	"cmp"
	"regexp"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	controls{table: "hardware.usb", action: "hardware.set_usb", every: 5 * time.Second, read: usbControls}.offer()
	controls{table: "hardware.thunderbolt", action: "hardware.set_thunderbolt", every: 10 * time.Second, read: boltControls}.offer()
}

const usbDevices = "/sys/bus/usb/devices/"

// plugged is a USB device by its model. All of one model share their settings, as udev tells them apart by that.
type plugged struct {
	vendor, product, title string
	folders                []string
}

func usbPlugged(h *Host) []plugged {
	names, _ := h.List(usbDevices)
	var out []plugged
	for _, name := range names {
		folder := usbDevices + name + "/"
		read := func(file string) string { text, _ := trimmed(h, folder+file); return text }
		p := plugged{vendor: read("idVendor"), product: read("idProduct"), folders: []string{folder}}
		// Hubs, also those inside of the machine, only pass on what others do.
		if p.vendor == "" || p.product == "" || read("bDeviceClass") == "09" {
			continue
		}
		if i := slices.IndexFunc(out, func(had plugged) bool { return had.vendor == p.vendor && had.product == p.product }); i >= 0 {
			out[i].folders = append(out[i].folders, folder)
			continue
		}
		p.title = usbTitle(read("manufacturer"), read("product"))
		out = append(out, p)
	}
	slices.SortStableFunc(out, func(a, b plugged) int { return cmp.Compare(strings.ToLower(a.title), strings.ToLower(b.title)) })
	return out
}

// usbTitle is what people call it. Many say the name of the maker twice, or "Generic".
func usbTitle(maker, product string) string {
	product = strings.ReplaceAll(product, "_", " ")
	first, _, _ := strings.Cut(maker, " ")
	switch {
	case product == "":
		return cmp.Or(maker, "Unknown device")
	case first == "" || strings.EqualFold(first, "generic") || strings.HasPrefix(strings.ToLower(product), strings.ToLower(first)):
		return product
	}
	return monitor{Make: maker, Model: product}.title()
}

func usbControls(h *Host) ([]control, error) {
	all := usbPlugged(h)
	var out []control
	for _, p := range all {
		// The first says it for all of its model.
		switches := func(name, label, about, file, on, off string) {
			now, err := trimmed(h, p.folders[0]+file)
			if err != nil || now != on && now != off {
				return
			}
			out = append(out, control{
				device: p.vendor + ":" + p.product, title: p.title, name: name, label: label, about: about, now: onOff(now == on),
				write: func(h *Host, to string) error {
					raw := map[string]string{"on": on, "off": off}[to]
					var writes []onDevice
					for _, folder := range p.folders {
						writes = append(writes, onDevice{folder + file, raw})
					}
					match := []string{"ACTION", "add", "SUBSYSTEM", "usb", "ENV{DEVTYPE}", "usb_device", "ATTR{idVendor}", p.vendor, "ATTR{idProduct}", p.product}
					return lasting(h, "usb."+p.vendor+"-"+p.product+"."+name, now, raw, rule(match, onDevice{file, raw}), writes...)
				},
			})
		}
		switches("wake", "Wakes the machine", "", "power/wakeup", "enabled", "disabled")
		switches("saving", "Power saving", "It sleeps while it isn't used. Turn this off if it is slow to respond, or drops out.", "power/control", "auto", "on")
	}
	if len(out) == 0 {
		return nil, Absent("no USB devices with settings")
	}
	return out, nil
}

var (
	boltDevice = regexp.MustCompile(`^ \S+ (\S.*)$`)
	boltField  = regexp.MustCompile("^[ |`]+- ([a-z ]+):\\s+(.*)$")
)

// boltControls are the Thunderbolt and USB4 devices. One that may connect can read and write memory, unless the
// machine keeps it from that, so somebody has to allow it once.
func boltControls(h *Host) ([]control, error) {
	if !h.Has("boltctl") {
		return nil, Absent("boltctl, from the package bolt, is not installed")
	}
	said, err := h.Command("boltctl", "list")
	if err != nil {
		return nil, err
	}
	var devices []map[string]string
	for l := range strings.Lines(said) {
		l = strings.TrimRight(l, "\n")
		if m := boltField.FindStringSubmatch(l); m != nil && len(devices) > 0 {
			devices[len(devices)-1][m[1]] = m[2]
		} else if m := boltDevice.FindStringSubmatch(l); m != nil {
			devices = append(devices, map[string]string{"title": m[1]})
		}
	}
	var out []control
	for _, d := range devices {
		id := d["uuid"]
		if id == "" {
			continue
		}
		now := "none"
		if policy := d["policy"]; policy != "" {
			now = policy
		}
		about := titled(d["status"])
		if speed, _, _ := strings.Cut(d["rx speed"], " ="); speed != "" {
			about += " at " + speed
		}
		all := options("none", "Not allowed", "manual", "Only when you allow it each time", "auto", "Whenever it is plugged in")
		if now == "iommu" { // it is what is chosen for one that was there at the start, and says the same
			all = append(all, Option{Value: "iommu", Label: "While memory is protected"})
		}
		out = append(out, control{
			device: id, title: cmp.Or(d["title"], d["name"]), name: "connects", label: "Connects", about: about,
			now: now, options: withOption(all, now, titled(now)),
			write: func(h *Host, to string) error {
				switch {
				case to == "none":
					return asking(h, "boltctl", "forget", id)
				case now == "none":
					return asking(h, "boltctl", "enroll", "--policy="+to, id)
				}
				return asking(h, "boltctl", "config", "device.policy", id, to)
			},
		})
	}
	if len(out) == 0 {
		return nil, Absent("no Thunderbolt device")
	}
	return out, nil
}
