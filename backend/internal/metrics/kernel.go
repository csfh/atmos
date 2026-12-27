package metrics

import (
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// kernelLevels are numbers in files below /proc/sys. The kernel counts what it is asked to keep out of memory in its own
// way.
var kernelLevels = map[string]struct {
	file      string
	unit      Unit
	low, high float64
	step      float64
	usual     float64 // Linux's own, and of the files that can be watched Arch's
	also      []float64
}{
	"tweaks.swappiness":     {"vm/swappiness", Count, 0, 200, 5, 60, []float64{1}}, // Omarchy's
	"tweaks.cache_pressure": {"vm/vfs_cache_pressure", Count, 10, 500, 10, 100, nil},
	// These are 0 while the limit is a number of bytes, as Omarchy has it.
	"tweaks.dirty_ratio":      {"vm/dirty_ratio", Percent, 1, 80, 1, 20, []float64{0}},
	"tweaks.dirty_background": {"vm/dirty_background_ratio", Percent, 1, 50, 1, 10, []float64{0}},
	"tweaks.file_watches":     {"fs/inotify/max_user_watches", Count, 65536, 2097152, 65536, 524288, nil},
}

func init() {
	for name, s := range kernelLevels {
		Register(Level{
			Name: name, Unit: s.unit, Min: s.low, Max: s.high, Step: s.step, Also: s.also, Usual: &s.usual, On: Every(5 * time.Second), Keep: NoHistory,
			Read: func(h *Host) (float64, error) { return firstNumber(h, "/proc/sys/"+s.file) },
			Write: func(h *Host, v float64) error {
				if v == 0 && s.low > 0 { // not a level: this takes the setting away
					return unsetKernel(h, s.file)
				}
				return setKernel(h, s.file, decimal(v))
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
			return asking(h, "systemctl", either(on, "enable", "disable"), "--now", "fstrim.timer")
		},
	})
	Register(Toggle{
		Name: "tweaks.crash_reports", On: Every(5 * time.Second), Keep: NoHistory,
		Read:  func(h *Host) (bool, error) { return !h.Exists(h.Home(omarchyState + "toggles/crash-capture-off")), nil },
		Write: flipped("omarchy-toggle-crash-capture", "toggles/crash-capture-off"),
	})
	// It counts from the next start, as swap would have to be emptied first.
	Register(Choice{
		Name: "memory.swap_compression", On: Every(time.Minute), Keep: NoHistory,
		Find: func(h *Host) ([]Option, error) {
			text, err := h.Text("/sys/block/zram0/comp_algorithm")
			var all []Option
			for name := range strings.FieldsSeq(strings.Trim(text, "\n")) {
				name = strings.Trim(name, "[]")
				if about := compressions[name]; about != "" {
					all = append(all, Option{Value: name, Label: about})
				}
			}
			return all, err
		},
		Read: func(h *Host) (string, error) {
			text, err := h.Text("/sys/block/zram0/comp_algorithm")
			if err != nil || text == "" {
				return "", Lacks("compressed swap")
			}
			now, err := swapFormat.read(h)
			if now, _, _ = strings.Cut(now, "("); err != nil || strings.TrimSpace(now) != "" {
				now, _, _ = strings.Cut(strings.TrimSpace(now), " ")
				return now, err
			}
			_, running, _ := strings.Cut(text, "[")
			running, _, _ = strings.Cut(running, "]")
			return running, nil
		},
		Write: swapFormat.write,
	})
}

// compressions are those of swap in memory that are worth choosing between. The others are slower and no smaller.
var compressions = map[string]string{
	"lzo-rle": "LZO-RLE, balanced", "lz4": "LZ4, fastest", "zstd": "Zstandard, smallest",
}

// kernelFile is named so that it is read after all others, of which many begin with 99: of two files
// with the same setting the later one counts. The one there was before came too early for that.
const (
	kernelFile  = "/etc/sysctl.d/zz-atmos.conf"
	kernelEarly = "/etc/sysctl.d/99-atmos.conf"
)

// setKernel changes a kernel setting now and for the next start.
func setKernel(h *Host, file, value string) error {
	return writeKernel(h, file, value, `sysctl -q -p "$1"`)
}

// unsetKernel leaves a kernel setting to the other files again. One of theirs may be for something
// that this machine doesn't have, which is not what was asked for.
func unsetKernel(h *Host, file string) error {
	return writeKernel(h, file, "", `{ sysctl -q --system || :; }`)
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
	return asRoot(h, writeFile+` && rm -f "$2" && `+load, withKernelLine(text, strings.ReplaceAll(file, "/", "."), value), kernelFile, kernelEarly)
}

// withKernelLine is the text of the file with another value for a setting, or without it for "".
func withKernelLine(text, key, value string) string {
	keyOf := func(l string) string { name, _, _ := strings.Cut(l, "="); return strings.TrimSpace(name) }
	lines := slices.DeleteFunc(linesOf(text), func(l string) bool { return !strings.Contains(l, "=") })
	line := ""
	if value != "" {
		line = key + " = " + value
	}
	return fileOf(append([]string{byAtmos}, withLine(lines, func(l string) bool { return keyOf(l) == key }, line)...))
}
