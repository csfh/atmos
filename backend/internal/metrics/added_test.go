package metrics

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// The names are those that Omarchy gives, which only takes off a prefix in small letters.
func TestTheAddressOfATheme(t *testing.T) {
	for typed, want := range map[string][2]string{
		"https://github.com/some/omarchy-blue-theme.git": {"https://github.com/some/omarchy-blue-theme.git", "blue"},
		" github.com/some/Omarchy-Night-Sky/ ":           {"https://github.com/some/Omarchy-Night-Sky", "omarchy-night-sky"},
		"github.com/some/omarchy-Night-Sky/":             {"https://github.com/some/omarchy-Night-Sky", "night-sky"},
		"git@github.com:some/omarchy-red-theme.git":      {"git@github.com:some/omarchy-red-theme.git", "red"},
		"git@example.com:omarchy-red-theme.git":          {"git@example.com:omarchy-red-theme.git", "red"},
		"ssh://git@example.com:22/some/theme":            {"ssh://git@example.com:22/some/theme", "theme"},
		"":                                               {},
		"blue":                                           {},
		"github.com":                                     {},
		"https://github.com/some/x; reboot":              {},
		"https://github.com/some/$(reboot)":              {},
		"https://github.com/some/..":                     {},
		"ext::sh -c reboot":                              {},
		"file:///home/user/theme":                        {},
		"--upload-pack=x":                                {},
		"https://-example.com/some/theme":                {},
	} {
		address, name, err := addedThemes.at(typed)
		if address != want[0] || name != want[1] || (err == nil) != (want[0] != "") {
			t.Errorf("%q: %q %q %v", typed, address, name, err)
		}
	}
}

// "original" stands for no set at all.
func TestTheAddressOfAnIconSet(t *testing.T) {
	for typed, want := range map[string]string{
		"github.com/some/omarchy-flat-icons": "flat", "github.com/some/flat-theme": "flat-theme",
		"github.com/some/omarchy-original-icons": "", "flat": "",
	} {
		if _, name, err := addedIcons.at(typed); name != want || (err == nil) != (want != "") {
			t.Errorf("%q: %q %v", typed, name, err)
		}
	}
}

// Omarchy deletes a theme of the same name before it downloads the other.
func TestAThemeNeverReplacesAnother(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	mine := filepath.Join(root, "home/user/.config/omarchy/themes")
	for _, dir := range []string{filepath.Join(mine, "blue"), filepath.Join(root, "usr/share/omarchy/themes/nord")} {
		if err := os.MkdirAll(dir, 0o755); err != nil {
			t.Fatal(err)
		}
	}
	// One that the user works on elsewhere, also while that isn't there.
	if err := os.Symlink("/data/red", filepath.Join(mine, "red")); err != nil {
		t.Fatal(err)
	}
	for name, free := range map[string]bool{"blue": false, "nord": false, "red": false, "green": true} {
		_, err := h.Act("appearance.add_theme", metric.Args{"address": "github.com/some/omarchy-" + name + "-theme"})
		if did := strings.Join(h.Did(), "\n"); (err == nil) != free || strings.Contains(did, name) != free {
			t.Errorf("%s: %v %s", name, err, did)
		}
	}
}

// One that is in use, linked from elsewhere, or not the user's stays.
func TestOnlyAnAddedThemeIsRemoved(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	mine := filepath.Join(root, "home/user/.config/omarchy/themes")
	state := filepath.Join(root, "home/user/.local/state/omarchy/current")
	for _, dir := range []string{filepath.Join(mine, "blue"), filepath.Join(mine, "used"), filepath.Join(root, "work/red"), state} {
		if err := os.MkdirAll(dir, 0o755); err != nil {
			t.Fatal(err)
		}
	}
	if err := os.Symlink(filepath.Join(root, "work/red"), filepath.Join(mine, "red")); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(state, "theme.name"), []byte("used\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	for _, slug := range []string{"used", "red", "nord", "", ".", "..", "../themes", "blue/.."} {
		if _, err := h.Act("appearance.remove_theme", metric.Args{"slug": slug}); err == nil {
			t.Errorf("%q was removed", slug)
		}
	}
	if did := strings.Join(h.Did(), "\n"); did != "" {
		t.Errorf("it ran %s", did)
	}
	if _, err := h.Act("appearance.remove_theme", metric.Args{"slug": "blue"}); err != nil {
		t.Error(err)
	}
	if did := strings.Join(h.Did(), "\n"); !strings.HasPrefix(did, "gio trash ") || !strings.HasSuffix(did, "/.config/omarchy/themes/blue") {
		t.Errorf("it ran %s", did)
	}
}

// A set goes by the name that Omarchy lists, and its folder has another.
func TestAnAddedIconSetIsRemoved(t *testing.T) {
	root := t.TempDir()
	h := metric.NewHost(root, time.Now())
	for _, dir := range []string{"home/user/.config/omarchy/icons/soft-blue", "home/user/.config/omarchy/icons/in-use", "commands"} {
		if err := os.MkdirAll(filepath.Join(root, dir), 0o755); err != nil {
			t.Fatal(err)
		}
	}
	if err := os.WriteFile(filepath.Join(root, "commands/omarchy-icons-current"), []byte("In Use\n"), 0o600); err != nil {
		t.Fatal(err)
	}
	for name, goes := range map[string]bool{"In Use": false, "Papercraft": false, "Original": false, "../icons": false, "Soft Blue": true} {
		if _, err := h.Act("appearance.remove_icon_set", metric.Args{"name": name}); (err == nil) != goes {
			t.Errorf("%s: %v", name, err)
		}
	}
	if did := strings.Join(h.Did(), "\n"); strings.Count(did, "gio trash") != 1 || !strings.HasSuffix(did, "/.config/omarchy/icons/soft-blue") {
		t.Errorf("it ran %s", did)
	}
}
