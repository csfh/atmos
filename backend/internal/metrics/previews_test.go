package metrics

import (
	"errors"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

func TestPreviews(t *testing.T) {
	home := t.TempDir()
	t.Setenv("HOME", home)
	file := filepath.Join(home, "sea.png")
	write := func(name, text string, at time.Time) {
		t.Helper()
		if err := errors.Join(os.WriteFile(name, []byte(text), 0o600), os.Chtimes(name, at, at)); err != nil {
			t.Fatal(err)
		}
	}
	now := time.Now()
	h := metric.NewHost("", now)
	if small, err := previewOf(h, file); small != "" || err == nil {
		t.Errorf("without the file: %q, %v", small, err)
	}
	write(file, "one", now)
	small, err := previewOf(h, file)
	if small == "" || !errors.Is(err, os.ErrNotExist) {
		t.Fatalf("before it is made: %q, %v", small, err)
	}
	if err := os.MkdirAll(filepath.Dir(small), 0o700); err != nil {
		t.Fatal(err)
	}
	write(small, "small", now)
	if got, err := previewOf(h, file); got != small || err != nil {
		t.Errorf("once it is made: %q, %v", got, err)
	}
	write(small, "", now)
	if got, err := previewOf(h, file); got != "" || !errors.Is(err, errNoPreview) {
		t.Errorf("just after it failed: %q, %v", got, err)
	}
	write(small, "", now.Add(-25*time.Hour))
	if got, err := previewOf(h, file); got != small || !errors.Is(err, os.ErrNotExist) {
		t.Errorf("a day after it failed: %q, %v", got, err)
	}
	write(file, "another", now)
	if other, _ := previewOf(h, file); other == small || other == "" {
		t.Errorf("a changed file has the preview %q", other)
	}

	old := filepath.Join(filepath.Dir(small), "old.jpg")
	write(old, "old", now.Add(-91*24*time.Hour))
	tidyPreviews(filepath.Dir(small), now)
	left, _ := os.ReadDir(filepath.Dir(small))
	if len(left) != 1 || left[0].Name() != filepath.Base(small) {
		t.Errorf("tidying left %v", left)
	}
}

// With the real program, where there is one.
func TestMakePreview(t *testing.T) {
	for _, program := range []string{"ffmpegthumbnailer", "rsvg-convert", "magick"} {
		if _, err := exec.LookPath(program); err != nil {
			t.Skip(err)
		}
	}
	home := t.TempDir()
	t.Setenv("HOME", home)
	h := metric.NewHost("", time.Now())
	for _, name := range []string{"it's a sea.webp", "sea.png", "icon.svg", "broken.jpg", "broken.svg"} {
		file := filepath.Join(home, name)
		broken := strings.HasPrefix(name, "broken")
		if broken || name == "icon.svg" {
			text := "no picture"
			if !broken {
				text = `<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><circle cx="5" cy="5" r="5"/></svg>`
			}
			if err := os.WriteFile(file, []byte(text), 0o600); err != nil {
				t.Fatal(err)
			}
		} else if out, err := exec.Command("magick", "-size", "1600x900", "gradient:red-blue", file).CombinedOutput(); err != nil {
			t.Skipf("%v: %s", err, out)
		}
		small, _ := previewOf(h, file)
		err := makePreview(h, file, small)
		about, statErr := os.Stat(small)
		if statErr != nil || (err == nil) != (about.Size() > 0) || (err == nil) == broken {
			t.Errorf("%s: %v, %v", name, err, statErr)
		}
		if _, err := os.Stat(small + ".new"); err == nil {
			t.Errorf("%s left something unfinished", name)
		}
	}
}

func TestIcons(t *testing.T) {
	root := t.TempDir()
	put := func(names ...string) {
		t.Helper()
		for _, name := range names {
			file := filepath.Join(root, name)
			if err := errors.Join(os.MkdirAll(filepath.Dir(file), 0o700), os.WriteFile(file, []byte("x"), 0o600)); err != nil {
				t.Fatal(err)
			}
		}
	}
	const sizes, own = "usr/share/icons/hicolor/", "home/user/.local/share/icons/hicolor/"
	put(sizes+"16x16/apps/many.png", sizes+"64x64/apps/many.png", sizes+"512x512/apps/many.png", sizes+"64x64@2/apps/many.png",
		sizes+"16x16/apps/small.png", sizes+"48x48/apps/small.png", sizes+"16x16/apps/drawn.png", sizes+"scalable/apps/drawn.svg",
		own+"64x64/apps/mine.png", sizes+"64x64/apps/mine.png", "usr/share/pixmaps/old.png", "opt/app/logo.png")
	icons := newIcons(metric.NewHost(root, time.Now()))
	for name, want := range map[string]string{
		"many": "/" + sizes + "64x64/apps/many.png", "many.png": "/" + sizes + "64x64/apps/many.png",
		"small": "/" + sizes + "48x48/apps/small.png", "mine": "/" + own + "64x64/apps/mine.png",
		"old": "/usr/share/pixmaps/old.png", "/opt/app/logo.png": "/opt/app/logo.png",
		// A drawing is better than a tiny picture, but nothing makes a preview of it here.
		"drawn": "", "none": "", "": "", "/opt/app/gone.png": "", "../../etc/passwd": "",
	} {
		if got := icons.of(name); got != want {
			t.Errorf("%q has %q, not %q", name, got, want)
		}
	}
}
