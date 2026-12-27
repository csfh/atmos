package metrics

import (
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	// The kernel counts what it is asked to keep out of memory in its own way; these are files.
	for name, s := range map[string]struct {
		file      string
		unit      Unit
		low, high float64
		step      float64
		also      []float64
	}{
		"tweaks.swappiness":     {"vm/swappiness", Count, 0, 200, 5, []float64{1}}, // Omarchy's
		"tweaks.cache_pressure": {"vm/vfs_cache_pressure", Count, 10, 500, 10, nil},
		// These are 0 while the limit is a number of bytes, as Omarchy has it.
		"tweaks.dirty_ratio":      {"vm/dirty_ratio", Percent, 1, 80, 1, []float64{0}},
		"tweaks.dirty_background": {"vm/dirty_background_ratio", Percent, 1, 50, 1, []float64{0}},
		"tweaks.file_watches":     {"fs/inotify/max_user_watches", Count, 65536, 2097152, 65536, nil},
	} {
		Register(Level{
			Name: name, Unit: s.unit, Min: s.low, Max: s.high, Step: s.step, Also: s.also, On: Every(5 * time.Second), Keep: NoHistory,
			Read: func(h *Host) (float64, error) { return firstNumber(h, "/proc/sys/"+s.file) },
			Write: func(h *Host, v float64) error {
				if v < s.low && v == 0 {
					return unsetKernel(h, s.file)
				}
				return setKernel(h, s.file, luaValue(v))
			},
		})
	}
	Register(Toggle{
		Name: "tweaks.trim", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			state, err := unitProperty(h, "fstrim.timer", "ActiveState")
			return state == "active", err
		},
		Write: func(h *Host, on bool) error {
			return asking(h, "systemctl", map[bool]string{true: "enable", false: "disable"}[on], "--now", "fstrim.timer")
		},
	})
	Register(Toggle{
		Name: "tweaks.crash_reports", On: Every(5 * time.Second), Keep: NoHistory,
		Read:  func(h *Host) (bool, error) { return !h.Exists(h.Home(omarchyState + "toggles/crash-capture-off")), nil },
		Write: flipped("omarchy-toggle-crash-capture", "toggles/crash-capture-off"),
	})
}

// kernelFile is named so that it is read after all others, of which many begin with 99: of two files
// with the same setting the later one counts. The one there was before came too early for that.
const (
	kernelFile  = "/etc/sysctl.d/zz-atmos.conf"
	kernelEarly = "/etc/sysctl.d/99-atmos.conf"
)

// setKernel changes a kernel setting now and for the next start.
func setKernel(h *Host, file, value string) error {
	return writeKernel(h, file, value, "sysctl -q -p "+kernelFile)
}

// unsetKernel leaves a kernel setting to the other files again. One of theirs may be for something
// that this machine doesn't have, which is not what was asked for.
func unsetKernel(h *Host, file string) error {
	return writeKernel(h, file, "", "{ sysctl -q --system || :; }")
}

// kernelText is what Atmos has set, from the early file until there is the other.
func kernelText(h *Host) (string, error) {
	text, err := h.Text(kernelFile)
	if err == nil && text == "" {
		return h.Text(kernelEarly)
	}
	return text, err
}

func writeKernel(h *Host, file, value, load string) error {
	text, err := kernelText(h)
	if err != nil {
		return err
	}
	// One command, so one password: write the file, then load it. The text goes in as input.
	_, err = h.Do(Do{
		Name: "sh", Args: []string{"-c", "cat > " + kernelFile + " && chmod 644 " + kernelFile + " && rm -f " + kernelEarly + " && " + load},
		Input: withKernelLine(text, strings.ReplaceAll(file, "/", "."), value), Admin: true,
	})
	return err
}

// withKernelLine is the text of the file with another value for a setting, or without it for "".
func withKernelLine(text, key, value string) string {
	lines := []string{"# Written by Atmos."}
	for l := range strings.Lines(text) {
		if name, _, ok := strings.Cut(l, "="); ok && strings.TrimSpace(name) != key {
			lines = append(lines, strings.TrimSpace(l))
		}
	}
	if value != "" {
		lines = append(lines, key+" = "+value)
	}
	return strings.Join(lines, "\n") + "\n"
}
