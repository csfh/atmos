package metrics

import (
	"math"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// The recorder's file says when it began, and is left behind by one that crashed.
func TestRecordingTime(t *testing.T) {
	t.Setenv("XDG_RUNTIME_DIR", "/run/user/7")
	root, now := t.TempDir(), time.Now()
	file := filepath.Join(root, "run/user/7/omarchy-screenrecord-pid")
	for _, dir := range []string{filepath.Dir(file), filepath.Join(root, "proc/41")} {
		if err := os.MkdirAll(dir, 0o755); err != nil {
			t.Fatal(err)
		}
	}
	for _, c := range []struct {
		pid   string
		began time.Duration
		want  float64 // less than none if there is none
	}{{"", 0, -1}, {"41\n", 90 * time.Second, 90}, {"41\n", -time.Minute, 0}, {"42\n", time.Minute, -1}, {"\n", time.Minute, -1}} {
		if c.pid != "" {
			if err := os.WriteFile(file, []byte(c.pid), 0o600); err != nil {
				t.Fatal(err)
			}
			if err := os.Chtimes(file, now, now.Add(-c.began)); err != nil {
				t.Fatal(err)
			}
		}
		got, err := recordingTime(metric.NewHost(root, now))
		if c.want < 0 && (err == nil || err.Error() != "not recording") || c.want >= 0 && (err != nil || math.Abs(got-c.want) > 0.01) {
			t.Errorf("%q since %v: %v, %v", c.pid, c.began, got, err)
		}
	}
}

// The desktop's command ends a recording that is running, which nobody asks for who wants to begin one.
func TestRecordingIsNotEndedByAnother(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	if recording(h) {
		t.Fatal("a recording runs")
	}
	if err := os.MkdirAll(filepath.Join(root, "commands"), 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(root, "commands", "omarchy-capture-screenrecording --status"), nil, 0o644); err != nil {
		t.Fatal(err)
	}
	if !recording(h.Fresh()) {
		t.Fatal("no recording runs")
	}
	all := metric.Actions()
	record := all[slices.IndexFunc(all, func(a metric.Action) bool { return a.Name == "capture.record" })]
	if _, err := record.Run(h.Fresh(), metric.Args{"fullscreen": true}); err == nil || !strings.Contains(err.Error(), "already") {
		t.Errorf("another begins: %v", err)
	}
}

// What is heard in a recording is as it was set, and no recording starts while that can't be known.
func TestRecordingSound(t *testing.T) {
	all := metric.Actions()
	record := all[slices.IndexFunc(all, func(a metric.Action) bool { return a.Name == "capture.record" })]
	const desktop, microphone = " --with-desktop-audio", " --with-microphone-audio"
	for setting, want := range map[string]string{
		"": desktop, `{"capture.recording_sound": "none"}`: "", `{"capture.recording_sound": "microphone"}`: microphone,
		`{"capture.recording_sound": "both"}`: desktop + microphone, "{broken": "refused",
		`{"capture.recording_webcam": "large"}`:                                   desktop + " --with-webcam --webcam-size=large",
		`{"capture.recording_webcam": "none", "capture.recording_sound": "none"}`: "",
	} {
		root := t.TempDir()
		h := metric.NewHost(root, time.Now())
		file := filepath.Join(root, h.Home(".config/atmos/atmosd.json"))
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if setting != "" {
			if err := os.WriteFile(file, []byte(setting), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		_, err := record.Run(h, metric.Args{"fullscreen": false})
		if want == "refused" {
			if err == nil {
				t.Errorf("%s: it records", setting)
			}
			continue
		}
		ran := strings.Join(h.Did(), "\n")
		if !strings.HasSuffix(ran, "omarchy-capture-screenrecording"+want) {
			t.Errorf("%s: ran %q, want%s", setting, ran, want)
		}
	}
}

// Only what has a picture is a webcam, and none is opened to find out.
func TestHasWebcam(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	for _, step := range []struct {
		device, noted string
		want          bool
	}{{"", "", false}, {"0", "E:ID_V4L_CAPABILITIES=:\n", false}, {"1", "", false}, {"2", "E:ID_V4L_CAPABILITIES=:capture:\n", true}} {
		if step.device != "" {
			for file, text := range map[string]string{"sys/class/video4linux/video" + step.device + "/dev": "81:" + step.device + "\n", "run/udev/data/c81:" + step.device: step.noted} {
				file = filepath.Join(root, file)
				if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
					t.Fatal(err)
				}
				if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
					t.Fatal(err)
				}
			}
		}
		if got := hasWebcam(h.Fresh()); got != step.want {
			t.Errorf("with device %q: %t", step.device, got)
		}
	}
}
