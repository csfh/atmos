package metrics

import (
	"regexp"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

var (
	busName = regexp.MustCompile(`^i2c-(\d+)$`)
	vcpList = regexp.MustCompile(`vcp\((.*?)\)\s*(?:mccs_ver|mswhql|asset_eep|mpu|window|type|\)?$)`)
	vcpCode = regexp.MustCompile(`([0-9A-Fa-f]{2})(?:\(([0-9A-Fa-f ]*)\))?`)
)

// busOf is the wire that a display is asked over.
func busOf(h *Host, output string) (bus, folder string) {
	names, _ := h.List("/sys/class/drm")
	for _, name := range names {
		number, connector, ok := strings.Cut(name, "-")
		if !ok || connector != output || !strings.HasPrefix(number, "card") {
			continue
		}
		folder = "/sys/class/drm/" + name
		files, _ := h.List(folder)
		for _, file := range files { // DisplayPort has one of its own
			if m := busName.FindStringSubmatch(file); m != nil {
				return m[1], folder
			}
		}
		files, _ = h.List(folder + "/ddc/i2c-dev")
		for _, file := range files {
			if m := busName.FindStringSubmatch(file); m != nil {
				return m[1], folder
			}
		}
	}
	return "", folder
}

// offered are the codes that a display says it has, each with its values, if it lists them.
func offered(capabilities string) map[string][]string {
	m := vcpList.FindStringSubmatch(capabilities)
	if m == nil {
		return nil
	}
	out := map[string][]string{}
	for _, code := range vcpCode.FindAllStringSubmatch(m[1], -1) {
		out[strings.ToLower(code[1])] = strings.Fields(strings.ToLower(code[2]))
	}
	return out
}

// vcp is what a display says of one code: how it is, and how far it goes.
type vcp struct {
	now, most int
}

// answers reads lines such as `VCP 12 C 80 100`, `VCP 60 SNC x0f`, and `VCP 14 CNC x00 x0f x00 x05`.
func answers(out string) map[string]vcp {
	all := map[string]vcp{}
	for l := range strings.Lines(out) {
		f := strings.Fields(l)
		if len(f) < 4 || f[0] != "VCP" {
			continue
		}
		var numbers []int
		for _, word := range f[3:] {
			base := 10
			if hex, ok := strings.CutPrefix(word, "x"); ok {
				word, base = hex, 16
			}
			v, err := strconv.ParseInt(word, base, 32)
			if err != nil {
				numbers = nil
				break
			}
			numbers = append(numbers, int(v))
		}
		code := strings.ToLower(f[1])
		switch {
		case f[2] == "C" && len(numbers) == 2:
			all[code] = vcp{numbers[0], numbers[1]}
		case f[2] == "CNC" && len(numbers) == 4:
			all[code] = vcp{numbers[2]<<8 | numbers[3], numbers[0]<<8 | numbers[1]}
		case f[2] == "SNC" && len(numbers) == 1:
			all[code] = vcp{now: numbers[0]}
		}
	}
	return all
}
