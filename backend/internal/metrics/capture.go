package metrics

import (
	"errors"
	"fmt"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Text{
		Name: "capture.screenshot_folder", On: Every(polled), Keep: NoHistory,
		Read:  func(h *Host) (string, error) { return screenshotFolder(h) },
		Check: folder,
		Write: func(h *Host, dir string) error { return setEnvironment(h, "OMARCHY_SCREENSHOT_DIR", expand(h, dir)) },
	})
	Register(Text{
		Name: "capture.recording_folder", On: Every(polled), Keep: NoHistory,
		Read:  func(h *Host) (string, error) { return recordingFolder(h) },
		Check: folder,
		Write: func(h *Host, dir string) error { return setEnvironment(h, "OMARCHY_SCREENRECORD_DIR", expand(h, dir)) },
	})
	Register(Toggle{
		Name: "capture.recording", On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (bool, error) { return recording(h), nil },
	})
	Register(Timeseries{
		Name: "capture.recording_time", Unit: Seconds, Every: time.Second, Keep: LatestOnly(),
		Read: One(recordingTime),
	})
	Register(Choice{
		Name: "capture.recording_sound", Options: []string{"none", "desktop", "microphone", "both"}, On: Every(polled), Keep: NoHistory,
		Read:  recordingSound,
		Write: func(h *Host, v string) error { return setOwn(h, "capture.recording_sound", v, "desktop") },
	})
	Register(Choice{
		Name: "capture.recording_webcam", Options: []string{"none", "small", "medium", "large"}, On: Every(polled), Keep: NoHistory,
		Read: func(h *Host) (string, error) {
			if !hasWebcam(h) {
				return "", Absent("no webcam")
			}
			return recordingWebcam(h)
		},
		Write: func(h *Host, v string) error { return setOwn(h, "capture.recording_webcam", v, "none") },
	})
	Offer(Action{Name: "capture.screenshot", Takes: []Column{TextColumn("area")}, Run: func(h *Host, a Args) (string, error) {
		if !slices.Contains([]string{"smart", "region", "windows", "fullscreen"}, a.Text("area")) {
			return "", fmt.Errorf("there is no %q", a.Text("area"))
		}
		return "", h.LaunchWith(captureFolders(h), "omarchy-capture-screenshot", a.Text("area"))
	}})
	Offer(Action{Name: "capture.record", Takes: []Column{FlagColumn("fullscreen")}, Run: func(h *Host, a Args) (string, error) {
		// The command is a switch, and would end the one there is.
		if recording(h) {
			return "", errors.New("a recording is already in progress")
		}
		// Without knowing it, nobody's voice is recorded.
		sound, err := recordingSound(h)
		if err != nil {
			return "", err
		}
		webcam, err := recordingWebcam(h)
		if err != nil {
			return "", err
		}
		var args []string
		if sound == "desktop" || sound == "both" {
			args = append(args, "--with-desktop-audio")
		}
		if sound == "microphone" || sound == "both" {
			args = append(args, "--with-microphone-audio")
		}
		// Without one, Omarchy says so and records the rest.
		if webcam != "none" {
			args = append(args, "--with-webcam", "--webcam-size="+webcam)
		}
		if a.Flag("fullscreen") {
			args = append(args, "--fullscreen")
		}
		return "", h.LaunchWith(captureFolders(h), "omarchy-capture-screenrecording", args...)
	}})
	// What these find goes to the clipboard.
	for name, command := range map[string][]string{
		"capture.text": {"omarchy-capture-text"}, "capture.qr": {"omarchy-capture-qr"}, "capture.color": {"hyprpicker", "-a"},
	} {
		Offer(Action{Name: name, Run: func(h *Host, _ Args) (string, error) {
			return "", h.Launch(command[0], command[1:]...)
		}})
	}
	Offer(Action{Name: "capture.stop", Run: func(h *Host, _ Args) (string, error) {
		return "", slowly(h, "omarchy-capture-screenrecording", "--stop-recording")
	}})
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

// recordingSound is what is heard in recordings started from here. Omarchy takes it with each one, and has no
// setting for it.
func recordingSound(h *Host) (string, error) {
	return own(h, "capture.recording_sound", "desktop")
}

// recordingWebcam is how large the webcam is shown in recordings started from here, for which Omarchy has no
// setting either.
func recordingWebcam(h *Host) (string, error) {
	return own(h, "capture.recording_webcam", "none")
}

// hasWebcam asks what udev noted of each video device, as opening one can switch its light on. A webcam mostly has
// several, and only some have a picture.
func hasWebcam(h *Host) bool {
	const devices = "/sys/class/video4linux"
	all, _ := h.List(devices)
	return slices.ContainsFunc(all, func(name string) bool {
		number, _ := h.Text(devices + "/" + name + "/dev")
		noted, _ := h.Text("/run/udev/data/c" + strings.TrimSpace(number))
		return strings.Contains(noted, ":capture:")
	})
}

// openFolder shows a folder in the user's file manager. Those of captures are made with the first one.
func openFolder(h *Host, dir string) error {
	if info, err := os.Stat(h.Path(dir)); err != nil || !info.IsDir() {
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

// captureFolders goes along with a capture started from here: what is already running, atmosd
// too, doesn't have a variable that was set since.
func captureFolders(h *Host) []string {
	var out []string
	for _, variable := range []string{"OMARCHY_SCREENSHOT_DIR", "OMARCHY_SCREENRECORD_DIR"} {
		if dir, ok := setHere(h, variable); ok {
			out = append(out, variable+"="+dir)
		}
	}
	return out
}

// recordingTime is how long the recording has been going on. Omarchy writes down the number of the recorder's
// process as that begins, and leaves it there if the recorder ends by itself.
func recordingTime(h *Host) (float64, error) {
	none := Absent("not recording")
	file := h.Path(filepath.Join(os.Getenv("XDG_RUNTIME_DIR"), "omarchy-screenrecord-pid"))
	info, err := os.Stat(file)
	if err != nil {
		return 0, none
	}
	id, err := os.ReadFile(file)
	if number := strings.TrimSpace(string(id)); err != nil || number == "" || !h.Exists("/proc/"+number) {
		return 0, none
	}
	return max(0, h.Now.Sub(info.ModTime()).Seconds()), nil
}

// recording is whether the screen is being recorded, by whatever began it.
func recording(h *Host) bool {
	_, err := h.Command("omarchy-capture-screenrecording", "--status")
	return err == nil
}
