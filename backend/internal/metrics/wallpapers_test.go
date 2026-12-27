package metrics

import (
	"errors"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// A wallpaper is copied once, and never over another one.
func TestAWallpaperReplacesNone(t *testing.T) {
	root := machine(t, "before")
	put := func(path, text string) {
		_ = os.MkdirAll(filepath.Dir(root+path), 0o755)
		if err := os.WriteFile(root+path, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	h := metric.NewHost(root, time.Now())
	add := func(file string) {
		if _, err := h.Act("appearance.add_wallpaper", args{"file": file}); err != nil {
			t.Fatalf("%s: %v", file, err)
		}
	}
	own := "/home/user/.config/omarchy/backgrounds/tokyo-night/"
	put("/data/a/SEA.JPG", "\xff\xd8\xff one")
	put("/data/b/SEA.JPG", "\xff\xd8\xff two")
	put("/data/waves.mp4", "\x00\x00\x00\x20ftypisom")
	put("/data/waves.webm", "\x1a\x45\xdf\xa3 waves")
	for _, file := range []string{"/data/a/SEA.JPG", "/data/b/SEA.JPG", "/data/a/SEA.JPG", "/data/b/SEA.JPG", "/data/waves.mp4", "/data/waves.webm", own + "SEA.JPG"} {
		add(file)
	}
	names, err := h.List(own)
	if want := []string{"SEA-2.JPG", "SEA.JPG", "my_dog.jpg", "waves.mp4", "waves.webm"}; err != nil || !slices.Equal(names, want) {
		t.Errorf("%v %v", names, err)
	}
	if text, _ := h.Text(own + "SEA.JPG"); text != "\xff\xd8\xff one" {
		t.Errorf("the first one became %q", text)
	}
	if text, _ := h.Text(own + "SEA-2.JPG"); text != "\xff\xd8\xff two" {
		t.Errorf("the second one is %q", text)
	}
}

// The wallpaper that is shown goes only once another one is.
func TestAShownWallpaperIsReplacedFirst(t *testing.T) {
	defer func(was time.Duration) { switching = was }(switching)
	switching = 200 * time.Millisecond
	root := machine(t, "before")
	h := metric.NewHost(root, time.Now())
	dog := "/home/user/.config/omarchy/backgrounds/tokyo-night/my_dog.jpg"
	link := root + "/home/user/.local/state/omarchy/current/background"
	show := func(file string) {
		if err := errors.Join(os.Remove(link), os.Symlink(file, link)); err != nil {
			t.Error(err)
		}
	}
	trashed := func() bool {
		return slices.ContainsFunc(h.Did(), func(line string) bool { return strings.HasPrefix(line, "gio trash") })
	}
	sea, err := os.Readlink(link)
	if err != nil {
		t.Fatal(err)
	}
	show(root + dog)
	remove := args{"file": dog}
	if _, err := h.Act("appearance.remove_wallpaper", remove); err == nil || trashed() {
		t.Fatalf("removed while it is shown: %v", err)
	}
	switching = 10 * time.Second
	time.AfterFunc(100*time.Millisecond, func() { show(sea) })
	if _, err := h.Act("appearance.remove_wallpaper", remove); err != nil || !trashed() {
		t.Fatalf("not removed: %v", err)
	}
	if set := h.Did()[0]; !strings.HasSuffix(set, "/1-the-sea.png") {
		t.Errorf("shows something else instead: %s", set)
	}
}
