package metrics

import (
	"cmp"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	controls{table: "hardware.thunderbolt", action: "hardware.set_thunderbolt", every: 10 * time.Second, read: boltControls}.offer()
}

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
		return nil, Lacks("Thunderbolt device")
	}
	return out, nil
}
