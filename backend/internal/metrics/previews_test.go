package metrics

import (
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
	if folder := h.Home(previews); filepath.Dir(small) != filepath.Clean(folder) {
		t.Errorf("%s is not in %s", small, folder)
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
	realPrograms(t)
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
		err := makePreview(h, file, file, small)
		about, statErr := os.Stat(small)
		if statErr != nil || (err == nil) != (about.Size() > 0) || (err == nil) == broken {
			t.Errorf("%s: %v, %v", name, err, statErr)
		}
		if _, err := os.Stat(small + ".new"); err == nil {
			t.Errorf("%s left something unfinished", name)
		}
	}
	// One that changes twice has two, the last of which is of what it is now.
	file, small := filepath.Join(home, "sea.png"), ""
	for i := range 2 {
		at := time.Now().Add(time.Duration(i+1) * time.Hour)
		if err := os.Chtimes(file, at, at); err != nil {
			t.Fatal(err)
		}
		small, _ = previewOf(h, file)
		if err := makePreview(h, file, file, small); err != nil {
			t.Fatal(err)
		}
	}
	if all, _ := filepath.Glob(previewsOf(h, file) + "*"); len(all) != 2 || !slices.Contains(all, small) {
		t.Errorf("%v, of which %s is the last", all, small)
	}
}

// Every theme draws the icons again. The preview before the last one stays, as the window may still show it.
func TestEarlierPreviewsGo(t *testing.T) {
	dir, now := t.TempDir(), time.Now()
	for name, age := range map[string]int{"a-1": 4, "a-2": 3, "a-3": 2, "a-4": 1, "b-1": 9, "a-5.7.new": 9} {
		file, at := filepath.Join(dir, name), now.Add(-time.Duration(age)*time.Hour)
		if err := errors.Join(os.WriteFile(file, []byte("x"), 0o600), os.Chtimes(file, at, at)); err != nil {
			t.Fatal(err)
		}
	}
	dropEarlier(dir, "a-", "a-4")
	var left []string
	all, _ := os.ReadDir(dir)
	for _, e := range all {
		left = append(left, e.Name())
	}
	if want := []string{"a-3", "a-4", "a-5.7.new", "b-1"}; !slices.Equal(left, want) {
		t.Errorf("left %v, not %v", left, want)
	}
}
