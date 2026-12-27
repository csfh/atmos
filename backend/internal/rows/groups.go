package rows

import (
	"github.com/csfh/atmos/backend/internal/machine"
	"github.com/csfh/atmos/backend/internal/metric"
	"github.com/csfh/atmos/backend/internal/view"
)

// Groups are the groups of the account, each with what it allows, as their names alone say little.
func Groups(m machine.Machine) []view.Entry {
	own, _ := m.Text("accounts.user")
	return each(m, "accounts.groups", func(r metric.Row) view.Entry {
		name := r.Text("name")
		about := allows(name)
		if name == own {
			about = "Your own group, for the files you create."
		}
		return view.Entry{Key: name, Title: name, Detail: view.Details(about)}
	})
}

// allowed is what Arch Linux and its packages let the members of a group do.
var allowed = map[string]string{
	"wheel":           "Can make changes as an administrator.",
	"docker":          "Can control Docker, which gives full access to this machine.",
	"libvirt":         "Can manage virtual machines.",
	"kvm":             "Can run virtual machines at full speed.",
	"input":           "Can read all keyboards, mice, and game controllers.",
	"video":           "Can use cameras and other video devices.",
	"render":          "Can use graphics cards for drawing and computing.",
	"audio":           "Can use sound devices directly.",
	"gamemode":        "Can give games a higher priority with GameMode.",
	"disk":            "Can read and change everything on all drives.",
	"storage":         "Can use tape drives and similar storage directly.",
	"optical":         "Can use CD and DVD drives.",
	"lp":              "Can use printers directly.",
	"uucp":            "Can use serial ports.",
	"i2c":             "Can use the I²C bus, such as for the brightness of displays.",
	"adm":             "Can read the logs of the whole system.",
	"systemd-journal": "Can read the logs of the whole system.",
	"wireshark":       "Can record network traffic.",
}

// allows is what a group lets its members do, or nothing if it is not one that is said of.
func allows(group string) string { return allowed[group] }
