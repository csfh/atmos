package metrics

import (
	"context"
	"path/filepath"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// Omarchy saves screenshots as PNG and recordings as MP4, and has no setting for that. So atmosd
// turns each new one into the format that is wanted, however it was taken.
func init() {
	Register(Choice{
		Name: "capture.screenshot_format", Options: []string{"png", "jpg", "webp"}, On: Every(polled), Keep: NoHistory,
		Read:  format("capture.screenshot_format", "magick", "png"),
		Write: func(h *Host, v string) error { return setOwn(h, "capture.screenshot_format", v, "png") },
	})
	Register(Choice{
		Name: "capture.recording_format", Options: []string{"mp4", "mkv", "webm", "gif"}, On: Every(polled), Keep: NoHistory,
		Read:  format("capture.recording_format", "ffmpeg", "mp4"),
		Write: func(h *Host, v string) error { return setOwn(h, "capture.recording_format", v, "mp4") },
	})
	Attend(Duty{
		Name: "capture.screenshots", Follows: []string{"capture.screenshot_format", "capture.screenshot_folder"},
		Run: func(ctx context.Context, h *Host) error {
			return convertNew(ctx, h, "capture.screenshot", converter{prefix: "screenshot-", from: ".png", make: picture})
		},
	})
	Attend(Duty{
		Name: "capture.recordings", Follows: []string{"capture.recording_format", "capture.recording_folder"},
		Run: func(ctx context.Context, h *Host) error {
			return convertNew(ctx, h, "capture.recording", converter{prefix: "screenrecording-", from: ".mp4", make: video})
		},
	})
}

func format(name, program, usual string) func(*Host) (string, error) {
	return func(h *Host) (string, error) {
		if !h.Has(program) {
			return "", Absent(program + ", which changes the format, is not installed")
		}
		return own(h, name, usual)
	}
}

func picture(h *Host, from, to string) error {
	// JPEG has no see-through parts, such as around a window with a shadow.
	args := []string{from, "-quality", "92"}
	if strings.HasSuffix(to, ".jpg") {
		args = append(args, "-background", "white", "-flatten")
	}
	return h.Run("magick", append(args, to)...)
}

func video(h *Host, from, to string) error {
	if err := videoTo(h, from, to); err != nil {
		return err
	}
	if !strings.HasSuffix(to, ".mkv") { // the others can take longer than anybody waits for
		_ = h.Run("omarchy-notification-send", "The recording is converted", strings.TrimPrefix(filepath.Base(to), ".atmos-"))
	}
	return nil
}

func videoTo(h *Host, from, to string) error {
	var how []string
	switch filepath.Ext(to) {
	case ".mkv":
		how = []string{"-map", "0", "-c", "copy"}
	case ".webm":
		how = []string{"-c:v", "libvpx-vp9", "-crf", "32", "-b:v", "0", "-row-mt", "1", "-deadline", "good", "-cpu-used", "4", "-c:a", "libopus"}
	case ".gif":
		how = []string{"-vf", "fps=15,scale='min(960,iw)':-1:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse"}
	}
	args := append([]string{"ffmpeg", "-nostdin", "-y", "-loglevel", "error", "-i", from}, how...)
	_, err := h.Do(Do{Name: "nice", Args: append(args, to), Within: 6 * time.Hour})
	return err
}
