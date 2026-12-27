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

func TestInSet(t *testing.T) {
	h := metric.NewHost(t.TempDir(), time.Now())
	const own, omarchy = "/home/user/.config/omarchy/icons/", "/usr/share/omarchy/icons/"
	put := func(file string) {
		t.Helper()
		if err := errors.Join(os.MkdirAll(filepath.Dir(h.Path(file)), 0o700), os.WriteFile(h.Path(file), []byte("x"), 0o600)); err != nil {
			t.Fatal(err)
		}
	}
	for _, file := range []string{
		omarchy + "paper-craft/foot.svg.tpl", omarchy + "paper-craft/mpv.svg.tpl", own + "paper-craft/foot.svg",
		own + "cloned/.git/HEAD", own + "cloned/mpv.svg",
	} {
		put(file)
	}
	if err := os.Symlink("/etc/passwd", h.Path(own+"cloned/foot.svg")); err != nil {
		t.Fatal(err)
	}
	for _, c := range [][3]string{
		{"Paper Craft", "foot", own + "paper-craft/foot.svg"},
		{"Paper Craft", "mpv", omarchy + "paper-craft/mpv.svg.tpl"},
		{"Paper Craft", "steam", ""},
		{"Original", "foot", ""},
		{"Cloned", "mpv", own + "cloned/mpv.svg"},
		{"Cloned", "foot", ""},
	} {
		if got := inSet(h, c[0], c[1]); got != c[2] {
			t.Errorf("%s of %s is %q, not %q", c[1], c[0], got, c[2])
		}
	}
}

// With Omarchy's own command, where it is.
func TestDrawTemplates(t *testing.T) {
	const template = omarchyShare + "icons/papercraft/foot.svg.tpl"
	if _, err := exec.LookPath("omarchy-theme-set-templates"); err != nil {
		t.Skip(err)
	}
	if _, err := os.Stat(template); err != nil {
		t.Skip(err)
	}
	home := t.TempDir()
	t.Setenv("HOME", home)
	theme := filepath.Join(home, currentTheme)
	colors, err := os.ReadFile("testdata/before/home/user/" + currentTheme + "colors.toml")
	if err := errors.Join(err, os.MkdirAll(theme, 0o700), os.WriteFile(filepath.Join(theme, "colors.toml"), colors, 0o600)); err != nil {
		t.Fatal(err)
	}
	drawn := ""
	realPrograms(t)
	err = drawTemplates(metric.NewHost("", time.Now()), map[string]string{"foot": template}, func(app, picture string) {
		text, err := os.ReadFile(picture)
		if app != "foot" || err != nil {
			t.Errorf("%s: %v", app, err)
		}
		drawn = string(text)
	})
	if err != nil || !strings.Contains(drawn, "<svg") || strings.Contains(drawn, "{{") {
		t.Errorf("%v: %.200s", err, drawn)
	}
}
