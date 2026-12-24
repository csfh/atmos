package metrics

import (
	"os"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// restartNeeded says why the machine should be restarted, or "No". It is for the reasons that Omarchy asks to
// after an update.
func restartNeeded(h *Host) (string, error) {
	// An update replaces the modules of the running kernel, and then hardware that is
	// plugged in may not work.
	kernel, err := trimmed(h, "/proc/sys/kernel/osrelease")
	switch {
	case err != nil:
		return "No", err
	case !h.Exists("/usr/lib/modules/" + kernel):
		return "Yes, the kernel was updated", nil
	case asked(h):
		return "Yes, Omarchy asks for it", nil
	case strings.HasSuffix(runs(h, h.HyprlandProcess()), " (deleted)"):
		return "Yes, Hyprland was updated", nil
	}
	return "No", nil
}

// asked is whether something of Omarchy has asked for a restart since the last one. Only its own menu takes
// that back.
func asked(h *Host) bool {
	at, err := os.Stat(h.Path(h.Home(omarchyState + "reboot-required")))
	if err != nil {
		return false
	}
	up, err := firstNumber(h, "/proc/uptime")
	return err == nil && at.ModTime().After(h.Now.Add(-time.Duration(up*float64(time.Second))))
}

// restarters are the packages whose updates need a restart: the kernel that runs, and Hyprland.
func restarters(h *Host) []string {
	all := []string{"hyprland"}
	if kernel, err := trimmed(h, "/proc/sys/kernel/osrelease"); err == nil {
		if name, err := trimmed(h, "/usr/lib/modules/"+kernel+"/pkgbase"); err == nil && name != "" {
			all = append(all, name)
		}
	}
	return all
}
