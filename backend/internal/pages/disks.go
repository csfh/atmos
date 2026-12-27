package pages

import (
	"github.com/csfh/atmos/backend/internal/rows"
)

var disksPage = Page{
	Slug: "disks", Group: Devices, Label: "Disks",
	About: "Disk space, drives, and drive health.",
	Sections: []Section{
		{"Disk space", []Item{
			run("disks.show_usage", "Disk usage", "Shows which files and folders take up the most space. Opens in disktree.", "Open"),
			list(rows.Mounts, "No mounted disks", "disks.mounted"),
			with("disks.trash", "Trash", "Takes up space until you empty it.",
				whileSome(run("disks.empty_trash", "Empty the trash", "", "Empty").confirm("Everything in it is deleted for good, also on other drives. This can't be undone."))),
			set("disks.log_size", "System log limit", "The oldest messages are deleted beyond this. Asks for your password."),
		}},
		{"Drives", []Item{
			list(rows.Drives, "No drives", "disks.drives", "disks.mounted"),
		}},
		{"Disk activity", []Item{
			set("disk.read", "Read speed", ""),
			set("disk.written", "Write speed", ""),
			run("disks.speed_test", "Drive speed test", "Tests the drive that holds your home folder. Takes about 20 seconds.", "Start"),
		}},
		{"Related", []Item{
			link("monitor"),
			link("hardware"),
		}},
	},
}
