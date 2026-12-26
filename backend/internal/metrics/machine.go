package metrics

import (
	"cmp"
	"errors"
	"fmt"
	"io/fs"
	"math"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

const (
	boostFile  = "/sys/devices/system/cpu/cpufreq/boost"
	boostRule  = "/etc/tmpfiles.d/zz-atmos.conf"
	limineFile = "/boot/limine.conf"
	snapperOf  = "/etc/snapper/configs/root"
	shareFile  = ".config/hypr/xdph.conf"
	lights     = "/sys/class/leds/"
)

func init() {
	Register(Toggle{
		Name: "power.boost", On: Every(5 * time.Second), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			v, err := firstNumber(h, boostFile)
			return v != 0, err
		},
		Write: func(h *Host, on bool) error {
			// On is how it starts by itself.
			keep := "rm -f " + boostRule
			if !on {
				keep = "printf '# Written by Atmos.\\nw " + boostFile + " - - - - 0\\n' > " + boostRule
			}
			return h.Admin("sh", "-c", "echo "+map[bool]string{true: "1", false: "0"}[on]+" > "+boostFile+" && "+keep)
		},
	})
	Register(Choice{
		Name: "power.light", On: Every(5 * time.Second), Keep: NoHistory, Others: true,
		Find: always(automatic, "Automatic", "100", "Bright", "20", "Dim", "0", "Off"),
		Read: powerLight, Write: setPowerLight,
	})
	Register(Choice{
		Name: "startup.kernel", On: Every(time.Minute), Keep: NoHistory,
		Find: func(h *Host) ([]Option, error) {
			out, err := h.Command("omarchy-kernel", "list")
			var all []Option
			for _, name := range strings.Fields(out) {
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
			to := "timeout: " + luaValue(seconds)
			return h.Admin("sh", "-c", "PATH=/usr/bin:/usr/sbin; if grep -qE '^timeout:' "+limineFile+"; then sed -i -E 's/^timeout:.*/"+to+"/' "+limineFile+
				"; else sed -i '1i "+to+"' "+limineFile+"; fi && if grep -qsE '^ENABLE_ENROLL_LIMINE_CONFIG=\"?yes' "+limineMain+" "+limineParts+"*.conf; then limine-enroll-config; fi")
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
	journal := dropIn{file: "systemd/journald.conf", section: "Journal", key: "SystemMaxUse", then: "systemctl reload systemd-journald"}
	Register(Choice{
		Name: "disks.log_size", On: Every(time.Minute), Keep: NoHistory, Others: true,
		Find: func(h *Host) ([]Option, error) {
			all := options("50M", "50 MB", "100M", "100 MB", "250M", "250 MB", "500M", "500 MB", "1G", "1 GB", "4G", "4 GB")
			now, err := journal.read(h)
			if now == "" {
				return append(options(byDefault, "Automatic"), all...), err
			}
			return withOption(all, now, now+"B"), err
		},
		Read: func(h *Host) (string, error) {
			now, err := journal.read(h)
			return cmp.Or(now, byDefault), err
		},
		Write: func(h *Host, to string) error {
			if to == byDefault {
				to = ""
			}
			return journal.write(h, to)
		},
	})
	// It counts from the next start, as swap would have to be emptied first.
	swap := dropIn{file: "systemd/zram-generator.conf", section: "zram0", key: "compression-algorithm"}
	Register(Choice{
		Name: "memory.swap_compression", On: Every(time.Minute), Keep: NoHistory,
		Find: func(h *Host) ([]Option, error) {
			text, err := h.Text("/sys/block/zram0/comp_algorithm")
			var all []Option
			for _, name := range strings.Fields(strings.Trim(text, "\n")) {
				name = strings.Trim(name, "[]")
				if about := compressions[name]; about != "" { // the others are slower and no smaller
					all = append(all, Option{Value: name, Label: about})
				}
			}
			return all, err
		},
		Read: func(h *Host) (string, error) {
			text, err := h.Text("/sys/block/zram0/comp_algorithm")
			if err != nil || text == "" {
				return "", Absent("no compressed swap")
			}
			now, err := swap.read(h)
			if now, _, _ = strings.Cut(now, "("); err != nil || strings.TrimSpace(now) != "" {
				now, _, _ = strings.Cut(strings.TrimSpace(now), " ")
				return now, err
			}
			_, running, _ := strings.Cut(text, "[")
			running, _, _ = strings.Cut(running, "]")
			return running, nil
		},
		Write: swap.write,
	})
	Register(Choice{
		Name: "capture.share_rate", On: Files(polled, shareFile), Keep: NoHistory, Others: true,
		Find: func(h *Host) ([]Option, error) {
			all := options(byDefault, "As fast as it goes", "15", "15 per second", "30", "30 per second", "60", "60 per second")
			now, err := shareOption(h, "max_fps")
			return withOption(all, cmp.Or(now, byDefault), now+" per second"), err
		},
		Read: func(h *Host) (string, error) {
			now, err := shareOption(h, "max_fps")
			return cmp.Or(now, byDefault), err
		},
		Write: func(h *Host, to string) error {
			if to == byDefault {
				return setShareOption(h, "max_fps", "")
			}
			if err := oneWord(to); err != nil {
				return err
			}
			return setShareOption(h, "max_fps", to)
		},
	})
	Register(Toggle{
		Name: "capture.remember_share", On: Files(polled, shareFile), Keep: NoHistory,
		Read: func(h *Host) (bool, error) {
			now, err := shareOption(h, "allow_token_by_default")
			return now == "true" || now == "1", err
		},
		Write: func(h *Host, on bool) error {
			return setShareOption(h, "allow_token_by_default", strconv.FormatBool(on))
		},
	})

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
	compressions  = map[string]string{
		"lzo-rle": "LZO-RLE, balanced", "lz4": "LZ4, fastest", "zstd": "Zstandard, smallest",
	}
)

func kernelName(name string) string {
	return cmp.Or(map[string]string{
		"linux": "Arch", "linux-omarchy": "Omarchy", "linux-lts": "Long-term support", "linux-zen": "Zen", "linux-hardened": "Hardened",
	}[name], name)
}

// powerLamp is the light in the power button of machines with the controller of a Chromebook, as a Framework has.
func powerLamp(h *Host) (string, error) {
	names, _ := h.List(lights)
	for _, name := range names {
		if strings.HasPrefix(name, "chromeos:") && strings.HasSuffix(name, ":power") {
			return name, nil
		}
	}
	return "", Absent("no power light that Linux can set")
}

const lampTrigger = "chromeos-auto"

func powerLight(h *Host) (string, error) {
	name, err := powerLamp(h)
	if err != nil {
		return "", err
	}
	triggers, err := h.File(lights + name + "/trigger")
	if err != nil {
		return "", err
	}
	if strings.Contains(string(triggers), "["+lampTrigger+"]") {
		return automatic, nil
	}
	now, err := firstNumber(h, lights+name+"/brightness")
	most, _ := firstNumber(h, lights+name+"/max_brightness")
	if err != nil || most <= 0 {
		return "", cmp.Or(err, errors.New("the light doesn't say how bright it is"))
	}
	return luaValue(math.Round(now / most * 100)), nil
}

func setPowerLight(h *Host, to string) error {
	name, err := powerLamp(h)
	if err != nil {
		return err
	}
	match := []string{"SUBSYSTEM", "leds", "KERNEL", name}
	folder := lights + name + "/"
	if to == automatic {
		return lasting(h, "power.light", automatic, automatic, "", onDevice{folder + "trigger", lampTrigger})
	}
	percent, err := strconv.ParseFloat(to, 64)
	if err != nil {
		return err
	}
	most, err := firstNumber(h, folder+"max_brightness")
	if err != nil {
		return err
	}
	raw := luaValue(math.Round(percent * most / 100))
	return lasting(h, "power.light", automatic, to, rule(match, onDevice{"trigger", "none"}, onDevice{"brightness", raw}),
		onDevice{folder + "trigger", "none"}, onDevice{folder + "brightness", raw})
}

// shareLines finds the part of the portal's file that is about sharing the screen: from the line after its brace to
// the one that closes it.
func shareLines(text string) (lines []string, from, to int) {
	if text = strings.TrimRight(text, "\n"); text != "" {
		lines = strings.Split(text, "\n")
	}
	from = slices.IndexFunc(lines, func(l string) bool {
		return strings.HasPrefix(strings.TrimSpace(l), "screencopy") && strings.Contains(l, "{")
	}) + 1
	if from == 0 {
		return lines, 0, 0
	}
	to = slices.IndexFunc(lines[from:], func(l string) bool { return strings.HasPrefix(strings.TrimSpace(l), "}") })
	if to < 0 {
		return lines, from, len(lines)
	}
	return lines, from, from + to
}

func shareOption(h *Host, option string) (string, error) {
	text, err := h.Text(h.Home(shareFile))
	lines, from, to := shareLines(text)
	found := ""
	for _, l := range lines[from:to] {
		l, _, _ = strings.Cut(l, "#")
		if key, value, ok := strings.Cut(l, "="); ok && strings.TrimSpace(key) == option {
			found = strings.TrimSpace(value)
		}
	}
	return found, err
}

// setShareOption writes it down and starts the portal again, which only then reads it.
func setShareOption(h *Host, option, value string) error {
	err := h.Edit(h.Home(shareFile), func(text string) (string, error) {
		lines, from, to := shareLines(text)
		if from == 0 {
			lines = append(lines, "screencopy {", "}")
			from, to = len(lines)-1, len(lines)-1
		}
		var part []string
		for _, l := range lines[from:to] {
			if key, _, ok := strings.Cut(l, "="); !ok || strings.TrimSpace(key) != option {
				part = append(part, l)
			}
		}
		if value != "" {
			part = append(part, fmt.Sprintf("    %s = %s", option, value))
		}
		return strings.Join(slices.Concat(lines[:from], part, lines[to:]), "\n") + "\n", nil
	})
	if err != nil {
		return err
	}
	return h.Run("systemctl", "--user", "try-restart", "xdg-desktop-portal-hyprland.service")
}
