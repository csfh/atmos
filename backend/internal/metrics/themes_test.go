package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// Omarchy lists every link in the user's folder, also those that lead nowhere, and refuses to apply them.
func TestAThemeWhoseFolderIsGoneIsLeftOut(t *testing.T) {
	root := t.TempDir()
	own, packaged := filepath.Join(root, "home/user/.config/omarchy/themes"), filepath.Join(root, "usr/share/omarchy/themes")
	for _, dir := range []string{filepath.Join(own, "mine"), filepath.Join(root, "work/linked"), filepath.Join(packaged, "nord"), filepath.Join(root, "commands")} {
		if err := os.MkdirAll(dir, 0o755); err != nil {
			t.Fatal(err)
		}
	}
	for name, to := range map[string]string{"linked": filepath.Join(root, "work/linked"), "gone": filepath.Join(root, "work/gone"), "nord": filepath.Join(root, "work/nord")} {
		if err := os.Symlink(to, filepath.Join(own, name)); err != nil {
			t.Fatal(err)
		}
	}
	list := filepath.Join(root, "commands/omarchy-theme-list --folders")
	if err := os.WriteFile(list, []byte("gone\nlinked\nmine\nnord\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	all, err := themes(metric.NewHost(root, time.Now()))
	if err != nil {
		t.Fatal(err)
	}
	got := ""
	for _, theme := range all {
		got += theme.Value + " "
	}
	// Omarchy has a nord of its own.
	if got != "linked mine nord " {
		t.Errorf("listed %q", got)
	}
}

// The file of a wallpaper may be deleted while it is shown. The others can still be chosen.
func TestAWallpaperThatIsGoneLeavesTheOthers(t *testing.T) {
	root := t.TempDir()
	current := filepath.Join(root, "home/user/.local/state/omarchy/current")
	write := func(file, text string) {
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	write(filepath.Join(current, "theme.name"), "nord\n")
	write(filepath.Join(current, "theme/backgrounds/1-sea.png"), "x")
	if err := os.Symlink("/home/user/gone.png", filepath.Join(current, "background")); err != nil {
		t.Fatal(err)
	}
	h := metric.NewHost(root, time.Now())
	if _, err := wallpaper(h); err == nil || metric.Why(err) != "the current wallpaper is missing" {
		t.Errorf("the one in use gave %v", err)
	}
	all, err := wallpapers(h)
	if err != nil || len(all) != 1 || all[0].Label != "Sea" {
		t.Errorf("listed %v, %v", all, err)
	}
}
