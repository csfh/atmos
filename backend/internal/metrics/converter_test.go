package metrics

import (
	"context"
	"errors"
	"os"
	"os/exec"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// converting runs c on a new folder until the test ends, and returns how to look into the folder.
func converting(t *testing.T, c converter) (folder string, holds func(...string), stop func()) {
	t.Helper()
	c.folder = t.TempDir()
	ctx, cancel := context.WithCancel(t.Context())
	ended := make(chan error, 1)
	go func() { ended <- c.run(ctx, metric.NewHost(t.TempDir(), time.Now())) }()
	time.Sleep(50 * time.Millisecond) // until it watches
	stop = func() {
		cancel()
		if err := <-ended; err != nil {
			t.Error(err)
		}
	}
	return c.folder, func(want ...string) {
		t.Helper()
		var got []string
		for end := time.Now().Add(20 * time.Second); time.Now().Before(end); time.Sleep(5 * time.Millisecond) {
			got = nil
			entries, _ := os.ReadDir(c.folder)
			for _, e := range entries {
				got = append(got, e.Name())
			}
			if slices.Equal(got, want) {
				return
			}
		}
		t.Fatalf("the folder holds %q, not %q", got, want)
	}, stop
}

func save(t *testing.T, path, text string) {
	t.Helper()
	if err := os.WriteFile(path, []byte(text), 0o644); err != nil {
		t.Fatal(err)
	}
}

// upper is a format that is easy to check.
func upper(_ *metric.Host, from, to string) error {
	data, err := os.ReadFile(from)
	if err != nil || strings.Contains(string(data), "broken") {
		return errors.Join(err, errors.New("can't read it"))
	}
	return os.WriteFile(to, []byte(strings.ToUpper(string(data))), 0o644)
}

func TestNewCapturesGetTheirFormat(t *testing.T) {
	c := converter{prefix: "shot-", from: ".png", to: ".jpg", make: upper, settle: 20 * time.Millisecond, linger: 300 * time.Millisecond}
	folder, holds, stop := converting(t, c)
	defer stop()
	save(t, folder+"/shot-1.png", "one")
	holds("shot-1.jpg", "shot-1.png") // the message about it still opens the original
	holds("shot-1.jpg")
	if data, _ := os.ReadFile(folder + "/shot-1.jpg"); string(data) != "ONE" {
		t.Errorf("made %q", data)
	}

	// Changed again before it went: the change counts too.
	save(t, folder+"/shot-2.png", "two")
	holds("shot-1.jpg", "shot-2.jpg", "shot-2.png")
	time.Sleep(20 * time.Millisecond)
	save(t, folder+"/shot-2.png", "two, with an arrow")
	holds("shot-1.jpg", "shot-2.jpg")
	if data, _ := os.ReadFile(folder + "/shot-2.jpg"); string(data) != "TWO, WITH AN ARROW" {
		t.Errorf("made %q", data)
	}
}

func TestNothingIsLostOnTheWay(t *testing.T) {
	c := converter{prefix: "shot-", from: ".png", to: ".jpg", make: upper, settle: 20 * time.Millisecond, linger: 50 * time.Millisecond}
	folder, _, stop := converting(t, c)
	save(t, folder+"/holiday.png", "not a capture")
	save(t, folder+"/shot-1.png", "broken")
	save(t, folder+"/shot-2.jpg", "mine")
	save(t, folder+"/shot-2.png", "two")
	time.Sleep(300 * time.Millisecond)
	stop()
	for name, want := range map[string]string{"holiday.png": "not a capture", "shot-1.png": "broken", "shot-2.jpg": "mine", "shot-2.png": "two"} {
		if data, _ := os.ReadFile(folder + "/" + name); string(data) != want {
			t.Errorf("%s is now %q", name, data)
		}
	}
	if found, _ := filepath.Glob(folder + "/.atmos*"); found != nil {
		t.Errorf("left %q", found)
	}
}

func TestARecordingIsLeftAloneUntilItIsFinished(t *testing.T) {
	c := converter{prefix: "rec-", from: ".mp4", to: ".mkv", make: upper, settle: 40 * time.Millisecond, linger: 30 * time.Millisecond}
	folder, holds, stop := converting(t, c)
	defer stop()
	save(t, folder+"/rec-1-processed.mp4", "")
	save(t, folder+"/rec-1.mp4", "raw")
	time.Sleep(200 * time.Millisecond)
	holds("rec-1-processed.mp4", "rec-1.mp4")
	save(t, folder+"/rec-1-processed.mp4", "finished")
	if err := os.Rename(folder+"/rec-1-processed.mp4", folder+"/rec-1.mp4"); err != nil {
		t.Fatal(err)
	}
	holds("rec-1.mkv")
	if data, _ := os.ReadFile(folder + "/rec-1.mkv"); string(data) != "FINISHED" {
		t.Errorf("made %q", data)
	}
}

// With the real programs, where they are installed.
func TestEveryFormatComesOut(t *testing.T) {
	for _, program := range []string{"magick", "ffmpeg", "ffprobe"} {
		if _, err := exec.LookPath(program); err != nil {
			t.Skip(program + " is not installed")
		}
	}
	dir := t.TempDir()
	run := func(name string, args ...string) string {
		out, err := exec.Command(name, args...).CombinedOutput()
		if err != nil {
			t.Fatalf("%s: %s", name, out)
		}
		return strings.TrimSpace(string(out))
	}
	run("magick", "-size", "40x30", "xc:none", "-fill", "red", "-draw", "circle 20,15 20,5", dir+"/a.png")
	run("ffmpeg", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=d=1:s=64x48", "-f", "lavfi", "-i", "sine=d=1", "-shortest", dir+"/b.mp4")
	realPrograms(t)
	h := metric.NewHost("", time.Now())
	for _, to := range []string{"jpg", "webp"} {
		if err := picture(h, dir+"/a.png", dir+"/a."+to); err != nil {
			t.Fatal(err)
		}
		want := map[string]string{"jpg": "JPEG 40x30", "webp": "WEBP 40x30"}[to]
		if got := run("magick", "identify", "-format", "%m %wx%h", dir+"/a."+to); got != want {
			t.Errorf("%s is %s", to, got)
		}
	}
	for to, want := range map[string]string{"mkv": "h264 aac", "webm": "vp9 opus", "gif": "gif"} {
		if err := videoTo(h, dir+"/b.mp4", dir+"/b."+to); err != nil {
			t.Fatal(err)
		}
		if got := strings.Join(strings.Fields(run("ffprobe", "-v", "error", "-show_entries", "stream=codec_name", "-of", "csv=p=0", dir+"/b."+to)), " "); got != want {
			t.Errorf("%s has %s", to, got)
		}
	}
}
