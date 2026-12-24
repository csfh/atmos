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
