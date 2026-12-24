package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// A machine is to be restarted for the reasons that Omarchy asks to, and not for one from before it was.
func TestWhenARestartIsNeeded(t *testing.T) {
	now := time.Now()
	for what, c := range map[string]struct {
		kernel, hyprland string
		asked            time.Duration // how long ago, or 0 for never
		want             string
	}{
		"nothing new":             {"7.3.10-1-omarchy", "/usr/bin/Hyprland", 0, "No"},
		"no Hyprland":             {"7.3.10-1-omarchy", "", 0, "No"},
		"a new kernel":            {"7.3.11-1-omarchy", "/usr/bin/Hyprland (deleted)", 0, "Yes, the kernel was updated"},
		"a new Hyprland":          {"7.3.10-1-omarchy", "/usr/bin/Hyprland (deleted)", 0, "Yes, Hyprland was updated"},
		"asked for":               {"7.3.10-1-omarchy", "", time.Minute, "Yes, Omarchy asks for it"},
		"asked for before it was": {"7.3.10-1-omarchy", "", 2 * time.Hour, "No"},
	} {
		root := t.TempDir()
		put := func(path, text string) string {
			file := filepath.Join(root, path)
			if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
				t.Fatal(err)
			}
			if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
				t.Fatal(err)
			}
			return file
		}
		put("proc/sys/kernel/osrelease", "7.3.10-1-omarchy\n")
		put("proc/uptime", "3600.25 9000.00\n")
		put("usr/lib/modules/"+c.kernel+"/pkgbase", "linux-omarchy\n")
		if c.hyprland != "" {
			put("hyprland.lock", "77\nwayland-1\n")
			put("proc/77/comm", "Hyprland")
			if err := os.Symlink(c.hyprland, filepath.Join(root, "proc/77/exe")); err != nil {
				t.Fatal(err)
			}
		}
		if c.asked > 0 {
			at := now.Add(-c.asked)
			if err := os.Chtimes(put("home/user/.local/state/omarchy/reboot-required", ""), at, at); err != nil {
				t.Fatal(err)
			}
		}
		got, err := restartNeeded(metric.NewHost(root, now))
		if err != nil || got != c.want {
			t.Errorf("%s: %q, %v, and not %q", what, got, err, c.want)
		}
	}
}

// Which of the updates need one is known before.
func TestWhichUpdatesNeedARestart(t *testing.T) {
	root := machine(t, "before")
	kernel := filepath.Join(root, "usr/lib/modules/7.3.10-1-omarchy")
	if err := os.MkdirAll(kernel, 0o755); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(kernel, "pkgbase"), []byte("linux\n"), 0o644); err != nil {
		t.Fatal(err)
	}
	rows := listed("hyprland 0.57.2-1 -> 0.58.0-1\nlinux 7.3.10-1 -> 7.3.11-1\nlinux-firmware 1-1 -> 2-1\n\n", restarters(metric.NewHost(root, time.Now())))
	var need []any
	for _, row := range rows {
		if row["restart"] == true {
			need = append(need, row["name"])
		}
	}
	if len(rows) != 3 || len(need) != 2 || need[0] != "hyprland" || need[1] != "linux" {
		t.Errorf("%v", rows)
	}
}
