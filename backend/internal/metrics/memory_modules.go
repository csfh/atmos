package metrics

import (
	"cmp"
	"regexp"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Table{
		Name: "hardware.memory", On: Every(time.Hour), Key: "slot",
		Columns: []Column{TextColumn("slot"), NumberColumn("size", Bytes), TextColumn("kind"), TextColumn("speed"), TextColumn("maker")},
		Read:    memoryModules,
	})
}

// memoryModules reads what udev keeps from the firmware's tables, which only root may read.
func memoryModules(h *Host) ([]Row, error) {
	out, err := h.Command("udevadm", "info", "-q", "property", "/sys/class/dmi/id")
	if err != nil {
		return nil, err
	}
	modules := map[string]map[string]string{}
	for l := range strings.Lines(out) {
		name, value, _ := strings.Cut(strings.TrimSpace(l), "=")
		if rest, ok := strings.CutPrefix(name, "MEMORY_DEVICE_"); ok {
			number, field, _ := strings.Cut(rest, "_")
			if modules[number] == nil {
				modules[number] = map[string]string{}
			}
			modules[number][field] = value
		}
	}
	var rows []Row
	for number, m := range modules {
		bytes, _ := strconv.ParseFloat(m["SIZE"], 64)
		if bytes == 0 { // an empty slot
			continue
		}
		speed := cmp.Or(m["CONFIGURED_SPEED_MTS"], m["SPEED_MTS"])
		if speed != "" {
			speed += " MT/s"
		}
		slot := slotName(cmp.Or(strings.TrimSpace(m["BANK_LOCATOR"]+" "+m["LOCATOR"]), number))
		rows = append(rows, Row{"slot": slot, "size": bytes, "kind": m["TYPE"], "speed": speed, "maker": m["MANUFACTURER"]})
	}
	if len(rows) == 0 {
		return nil, Absent("the firmware doesn't report the memory modules")
	}
	sortRows(rows, "slot")
	return rows, nil
}

var amdSlot = regexp.MustCompile(`^P(\d+) CHANNEL (\w+) (DIMM \d+)$`)

// slotName writes `P0 CHANNEL A DIMM 0` as `Channel A, DIMM 0`. Other firmware has names of its own.
func slotName(name string) string {
	f := amdSlot.FindStringSubmatch(name)
	switch {
	case f == nil:
		return name
	case f[1] == "0":
		return "Channel " + f[2] + ", " + f[3]
	}
	return "Processor " + f[1] + ", channel " + f[2] + ", " + f[3]
}
