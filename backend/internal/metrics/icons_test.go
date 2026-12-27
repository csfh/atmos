package metrics

import (
	"errors"
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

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

// An app looks as it does in Omarchy's launcher: a drawing goes before a picture, and the user's before that of
// the system. Until there is a preview of it the picture stands in.
func TestDrawingsGoFirst(t *testing.T) {
	root := t.TempDir()
	const system, own = "/usr/share/icons/hicolor/", "/home/user/.local/share/icons/hicolor/"
	h := metric.NewHost(root, time.Now())
	put := func(file string) {
		t.Helper()
		if err := errors.Join(os.MkdirAll(filepath.Dir(h.Path(file)), 0o700), os.WriteFile(h.Path(file), []byte("x"), 0o600)); err != nil {
			t.Fatal(err)
		}
	}
	for _, file := range []string{system + "128x128/apps/a.png", system + "scalable/apps/a.svg", own + "scalable/apps/a.svg"} {
		put(file)
	}
	if got, want := newIcons(h).of("a"), system+"128x128/apps/a.png"; got != want {
		t.Errorf("without a preview: %q, not %q", got, want)
	}
	small, _ := previewOf(h, own+"scalable/apps/a.svg")
	put(small)
	if got := newIcons(h).of("a"); got != small {
		t.Errorf("with one: %q, not %q", got, small)
	}
}
