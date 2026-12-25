package metrics

import (
	"os"
	"path/filepath"
	"strings"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// A text that somebody wrote is only replaced once there is another, and goes to the trash. Omarchy's doesn't.
func TestTheTextOfTheScreensaverIsNotLost(t *testing.T) {
	for _, c := range []struct {
		name, now, drawn, action, then string
		trashed                        bool
	}{
		{"draw over one's own", "mine\n", "⣿⣿\n", "idle.draw_screensaver", "⣿⣿\n", true},
		{"draw over the logo", "logo\n", "⣿⣿\n", "idle.draw_screensaver", "⣿⣿\n", false},
		{"draw the first", "", "⣿⣿\n", "idle.draw_screensaver", "⣿⣿\n", false},
		{"nothing could be drawn", "mine\n", "", "idle.draw_screensaver", "mine\n", false},
		{"restore", "mine\n", "", "idle.restore_screensaver", "logo\n", true},
	} {
		root := t.TempDir()
		put := func(path, text string) {
			_ = os.MkdirAll(filepath.Dir(filepath.Join(root, path)), 0o755)
			if text == "" {
				return
			}
			if err := os.WriteFile(filepath.Join(root, path), []byte(text), 0o644); err != nil {
				t.Fatal(err)
			}
		}
		put(omarchyLogo, "logo\n")
		put("home/user/"+screensaverFile, c.now)
		put("effects/env LC_ALL=C.UTF-8 omarchy-transcode-ascii _data_me.svg _home_user_.cache_atmos_screensaver.txt/home/user/.cache/atmos/screensaver.txt", c.drawn)
		h := metric.NewHost(root, time.Now())
		given := args{}
		if c.action == "idle.draw_screensaver" {
			given["file"] = "/data/me.svg"
		}
		if _, err := h.Act(c.action, given); (err != nil) != (c.now == c.then) {
			t.Errorf("%s: %v", c.name, err)
		}
		if now, _ := h.Fresh().Text(h.Home(screensaverFile)); now != c.then {
			t.Errorf("%s: it became %q", c.name, now)
		}
		if did := strings.Join(h.Did(), "\n"); strings.Contains(did, "gio trash") != c.trashed {
			t.Errorf("%s: it ran %s", c.name, did)
		}
		if _, err := os.Stat(filepath.Join(root, "home/user/.cache/atmos/screensaver.txt")); err == nil {
			t.Errorf("%s: the draft stays", c.name)
		}
	}
}
