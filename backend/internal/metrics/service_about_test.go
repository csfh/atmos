package metrics

import (
	"os"
	"path/filepath"
	"testing"
	"time"

	"github.com/csfh/atmos/backend/internal/metric"
)

// A program is what its service says, the user's own or one of the system, which may have one of the same name.
func TestWhatTheServiceOfAProgramSays(t *testing.T) {
	root := t.TempDir()
	const user = "0::/user.slice/user-1000.slice/user@1000.service/"
	for file, text := range map[string]string{
		"usr/lib/systemd/system/fwupd.service": "[Unit]\nDescription=Firmware update daemon\n",
		"usr/lib/systemd/user/fwupd.service":   "[Unit]\nDescription=Another one\n",
		"usr/lib/systemd/system/vpn@.service":  "[Unit]\nDescription=The VPN\n",
		"usr/lib/systemd/user/wm@.service":     "[Unit]\nDescription=Main service for %I\n",
		"proc/1/cgroup":                        "0::/system.slice/fwupd.service\n",
		"proc/2/cgroup":                        user + "app.slice/fwupd.service\n",
		"proc/3/cgroup":                        "0::/system.slice/system-vpn.slice/vpn@home.service\n",
		"proc/4/cgroup":                        user + "session.slice/wm@hyprland.desktop.service\n",
		"proc/5/cgroup":                        user + "app.slice/app-foot-7.scope\n",
		"proc/6/cgroup":                        "0::/init.scope\n",
		"proc/7/cgroup":                        "0::/system.slice/gone.service\n",
	} {
		file = filepath.Join(root, file)
		if err := os.MkdirAll(filepath.Dir(file), 0o755); err != nil {
			t.Fatal(err)
		}
		if err := os.WriteFile(file, []byte(text), 0o644); err != nil {
			t.Fatal(err)
		}
	}
	h, w := metric.NewHost(root, time.Now()), new(workload)
	want := map[string]string{"1": "Firmware update daemon", "2": "Another one", "3": "The VPN", "4": "", "5": "", "6": "", "7": "", "8": ""}
	for range 2 { // and once more from memory
		for pid, about := range want {
			if got := w.serviceAbout(h, pid); got != about {
				t.Errorf("%s: %q, not %q", pid, got, about)
			}
		}
	}
}
