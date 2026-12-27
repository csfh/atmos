package metrics

import (
	"fmt"
	"regexp"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// appFolder is a folder with desktop entries, and whom those are from.
type appFolder struct{ path, from string }

// Flatpak puts the launchers and icons of its apps in these. It has some for everybody, and some for one user, who
// needs no password for them.
const (
	flatpaks    = "/var/lib/flatpak/exports/share"
	ownFlatpaks = ".local/share/flatpak/exports/share"
)

const packagedApps = "/usr/share/applications"

// appFolders are all of them. An entry in an earlier one goes before its namesakes.
func appFolders(h *Host) []appFolder {
	return []appFolder{
		{h.Home(".local/share/applications"), "You"}, {h.Home(ownFlatpaks + "/applications"), "Flatpak"},
		{flatpaks + "/applications", "Flatpak"}, {packagedApps, "Package"},
	}
}

// launchers are the names of the desktop entries in a folder, without their ending.
func launchers(h *Host, dir string) ([]string, error) {
	files, err := h.List(dir)
	var ids []string
	for _, file := range files {
		if id, ok := strings.CutSuffix(file, ".desktop"); ok {
			ids = append(ids, id)
		}
	}
	return ids, err
}

// Without a comma: see idsIn.
var desktopShape = regexp.MustCompile(`^[\p{L}\p{N}_][\p{L}\p{M}\p{N}_ .@+&'()!-]*$`)

func desktopID(id string) error {
	if !desktopShape.MatchString(id) {
		return fmt.Errorf("%q is not the name of an app", id)
	}
	return nil
}
