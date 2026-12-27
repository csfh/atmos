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
		return nil, Lacks("USB devices with settings")
	}
	return out, nil
}

var (
	boltDevice = regexp.MustCompile(`^ \S+ (\S.*)$`)
	boltField  = regexp.MustCompile("^[ |`]+- ([a-z ]+):\\s+(.*)$")
)
