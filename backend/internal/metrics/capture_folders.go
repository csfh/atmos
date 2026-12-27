package metrics

import (
	"errors"
	"path"
	"regexp"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Text{
		Name: "capture.screenshot_folder", On: Every(polled), Keep: NoHistory,
		Read:  screenshotFolder,
		Check: folder, Form: expand,
		Write:  func(h *Host, dir string) error { return setEnvironment(h, "OMARCHY_SCREENSHOT_DIR", dir) },
		Folder: true,
	})
	Register(Text{
		Name: "capture.recording_folder", On: Every(polled), Keep: NoHistory,
		Read:  recordingFolder,
		Check: folder, Form: expand,
		Write:  func(h *Host, dir string) error { return setEnvironment(h, "OMARCHY_SCREENRECORD_DIR", dir) },
		Folder: true,
	})
	Offer(Action{Name: "capture.open_folder", Takes: []Column{FlagColumn("recordings")}, Run: func(h *Host, a Args) (string, error) {
		find := screenshotFolder
		if a.Flag("recordings") {
			find = recordingFolder
		}
		dir, err := find(h)
		if err != nil {
			return "", err
		}
		return "", openFolder(h, dir)
	}})
}

// openFolder shows a folder in the user's file manager. The one for captures isn't there before the first capture.
func openFolder(h *Host, dir string) error {
	if !h.IsFolder(dir) {
		return errors.New("this folder doesn't exist yet")
	}
	return h.Launch("xdg-open", dir)
}

func folder(dir string) error {
	if err := oneLine(dir); err != nil {
		return err
	}
	if !strings.HasPrefix(dir, "/") && !strings.HasPrefix(dir, "~/") {
		return errors.New("enter a full path that starts with / or ~/")
	}
	return nil
}

// chosen is the whole path of a file that someone chose or typed.
func chosen(h *Host, file string) (string, error) {
	if err := folder(file); err != nil {
		return "", err
	}
	return expand(h, file), nil
}

func expand(h *Host, dir string) string {
	if rest, ok := strings.CutPrefix(dir, "~/"); ok {
		dir = h.Home(rest)
	}
	return path.Clean(dir)
}

var userDirs = regexp.MustCompile(`(?m)^XDG_(\w+)_DIR="\$HOME/([^"]*)"`)

// A folder set in omasnap's own settings.
var omasnapFolder = regexp.MustCompile(`(?m)^\s*directory\s*=\s*(.+?)\s*$`)

// screenshotFolder is where omasnap, which takes Omarchy's screenshots, puts them.
func screenshotFolder(h *Host) (string, error) {
	if dir, ok := setHere(h, "OMARCHY_SCREENSHOT_DIR"); ok {
		return dir, nil
	}
	text, err := h.Text(h.Home(".config/omasnap/omasnap.conf"))
	if found := omasnapFolder.FindStringSubmatch(text); found != nil {
		return expand(h, found[1]), err
	}
	pictures, also := userFolder(h, "PICTURES")
	return pictures + "/Screenshots", errors.Join(err, also)
}

func recordingFolder(h *Host) (string, error) {
	if dir, ok := setHere(h, "OMARCHY_SCREENRECORD_DIR"); ok {
		return dir, nil
	}
	return userFolder(h, "VIDEOS")
}

func userFolder(h *Host, usual string) (string, error) {
	text, err := h.Text(h.Home(".config/user-dirs.dirs"))
	for _, found := range userDirs.FindAllStringSubmatch(text, -1) {
		if found[1] == usual {
			return h.Home(found[2]), err
		}
	}
	return h.Home(titled(strings.ToLower(usual))), err
}

// captureFolders are the variables for a capture that is started from here. What already runs, atmosd too, doesn't have
// those that were set since.
func captureFolders(h *Host) []string {
	var out []string
	for _, variable := range []string{"OMARCHY_SCREENSHOT_DIR", "OMARCHY_SCREENRECORD_DIR"} {
		if dir, ok := setHere(h, variable); ok {
			out = append(out, variable+"="+dir)
		}
	}
	return out
}
