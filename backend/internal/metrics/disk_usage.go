package metrics

import (
	"fmt"
	"slices"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Offer(Action{Name: "disks.show_usage", Takes: []Column{TextColumn("path").Optional()}, Run: showUsage})
}

// diskMap is the program of Omarchy that shows what takes up the space on a disk.
const diskMap = "disktree"

const readAndEnter = 4 | 1

// showUsage opens it for a disk, by where that is, or for the one with the home folder.
func showUsage(h *Host, a Args) (string, error) {
	if !h.Has(diskMap) {
		return "", Absent(diskMap + " is not installed")
	}
	at := a.Text("path")
	if at == "" {
		// Parts of one disk can be in several places, which it knows how to put together.
		return "", h.Launch(diskMap, "--disk")
	}
	all, err := mounts(h)
	if err != nil {
		return "", err
	}
	if !slices.ContainsFunc(all, func(r Row) bool { return r["path"] == at && r["explorable"] == true }) {
		return "", fmt.Errorf("%q is not a disk that can be looked at", at)
	}
	return "", h.Launch(diskMap, at)
}
