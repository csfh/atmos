package metrics

import (
	"errors"
	"os"
	"path/filepath"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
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
				return "", Lacks("webcam")
			}
			return recordingWebcam(h)
		},
		Write: func(h *Host, v string) error { return setOwn(h, "capture.recording_webcam", v, "none") },
	})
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
	Offer(Action{Name: "capture.stop", Run: func(h *Host, _ Args) (string, error) {
		return "", slowly(h, "omarchy-capture-screenrecording", "--stop-recording")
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

func hasWebcam(h *Host) bool { return len(webcams(h)) > 0 }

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
