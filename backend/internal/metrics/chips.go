package metrics

import (
	"regexp"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Fact{Name: "hardware.npu", Read: func(h *Host) (string, error) {
		const folder = "/sys/class/accel/accel0/device/"
		name, _ := trimmed(h, folder+"vbnv")
		if name == "" {
			return "", Lacks("neural processor")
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
		return "", Lacks("embedded controller that Linux can ask")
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

var firmwareLevel = regexp.MustCompile(`HSI:(\d)`)
