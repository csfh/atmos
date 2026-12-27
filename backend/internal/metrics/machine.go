package metrics

import (
	"cmp"
	"errors"
	"io/fs"
	"regexp"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const (
	limineFile = "/boot/limine.conf"
	snapperOf  = "/etc/snapper/configs/root"
)

// setMenuTime gets the file and the seconds, and then where it says whether Limine checks that file.
const setMenuTime = `if grep -q "^timeout:" "$1"; then sed -i "s/^timeout:.*/timeout: $2/" "$1"; else sed -i "1i timeout: $2" "$1"; fi && if grep -qsE '^ENABLE_ENROLL_LIMINE_CONFIG="?yes' "$3" "$4"*.conf; then limine-enroll-config; fi`

func init() {
	Register(Choice{
		Name: "startup.kernel", On: Every(time.Minute), Keep: NoHistory,
		Find: func(h *Host) ([]Option, error) {
			out, err := h.Command("omarchy-kernel", "list")
			var all []Option
			for name := range strings.FieldsSeq(out) {
				all = append(all, Option{Value: name, Label: kernelName(name)})
			}
			return all, err
		},
		Read: func(h *Host) (string, error) {
			if !h.Has("omarchy-kernel") {
				return "", Absent("this Omarchy can't choose the kernel")
			}
			now, err := line(h, "omarchy-kernel", "get")
			if err == nil && now == "" {
				err = Absent("the boot menu decides which kernel starts")
			}
			return now, err
		},
		Write: func(h *Host, name string) error {
			if err := oneWord(name); err != nil {
				return err
			}
			return h.Admin("omarchy-kernel", "set", name)
		},
	})
	Register(Level{
		Name: "startup.menu_time", Unit: Seconds, Min: 0, Max: 30, Step: 1, On: Every(time.Minute), Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			text, err := h.File(limineFile)
			if errors.Is(err, fs.ErrPermission) {
				return 0, Absent("only the administrator can read the settings of the boot menu")
			}
			if err != nil {
				return 0, Absent("no Limine boot menu")
			}
			if m := menuTime.FindStringSubmatch(string(text)); m != nil {
				if m[1] == "no" { // it waits until somebody chooses
					return 0, Absent("the boot menu waits until you choose")
				}
				return strconv.ParseFloat(m[1], 64)
			}
			return 5, nil // as Limine has it
		},
		// Limine may check that nobody has changed its file, and then has to be told that it was meant.
		Write: func(h *Host, seconds float64) error {
			return asRoot(h, setMenuTime, "", limineFile, luaValue(seconds), limineMain, limineParts)
		},
	})
	Register(Level{
		Name: "startup.snapshots", Unit: Count, Min: 1, Max: 30, Step: 1, On: Every(time.Minute), Keep: NoHistory,
		Read: func(h *Host) (float64, error) {
			text, err := h.File(snapperOf)
			if err != nil {
				return 0, Absent("no snapshots of the system")
			}
			if m := snapshotLimit.FindStringSubmatch(string(text)); m != nil {
				return strconv.ParseFloat(m[1], 64)
			}
			return 0, errors.New("snapper doesn't say how many it keeps")
		},
		Write: func(h *Host, many float64) error {
			n := luaValue(many)
			return h.Admin("snapper", "-c", "root", "set-config", "NUMBER_LIMIT="+n, "NUMBER_LIMIT_IMPORTANT="+n)
		},
	})
}

func init() {
	Register(Fact{Name: "hardware.npu", Read: func(h *Host) (string, error) {
		const folder = "/sys/class/accel/accel0/device/"
		name, _ := trimmed(h, folder+"vbnv")
		if name == "" {
			return "", Absent("no neural processor")
		}
		if version, _ := trimmed(h, folder+"fw_version"); version != "" {
			name += ", firmware " + version
		}
		return name, nil
	}})
	Register(Fact{Name: "hardware.controller", Read: func(h *Host) (string, error) {
		text, _ := h.Text("/sys/class/chromeos/cros_ec/version")
		for l := range strings.Lines(text) {
			if version, ok := strings.CutPrefix(l, "RO version:"); ok {
				return strings.TrimSpace(version), nil
			}
		}
		return "", Absent("no embedded controller that Linux can ask")
	}})
	Register(Fact{Name: "security.firmware_level", Read: func(h *Host) (string, error) {
		out, err := h.Command("busctl", "get-property", "org.freedesktop.fwupd", "/", "org.freedesktop.fwupd", "HostSecurityId")
		if err != nil {
			return "", Absent("fwupd doesn't say")
		}
		m := firmwareLevel.FindStringSubmatch(out)
		if m == nil {
			return "", Absent("fwupd doesn't say")
		}
		return "Level " + m[1] + " of 4", nil
	}})
}

var (
	menuTime      = regexp.MustCompile(`(?m)^timeout:\s*(\d+|no)\s*$`)
	snapshotLimit = regexp.MustCompile(`(?m)^NUMBER_LIMIT="?(\d+)"?\s*$`)
	firmwareLevel = regexp.MustCompile(`HSI:(\d)`)
)

func kernelName(name string) string {
	return cmp.Or(map[string]string{
		"linux": "Arch", "linux-omarchy": "Omarchy", "linux-lts": "Long-term support", "linux-zen": "Zen", "linux-hardened": "Hardened",
	}[name], name)
}
