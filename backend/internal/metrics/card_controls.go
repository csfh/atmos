package metrics

import (
	"cmp"
	"math"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	controls{table: "graphics.controls", action: "graphics.set", every: 5 * time.Second, read: cardControls}.offer()
}

// workloads are the names that the driver has for what a card is tuned for.
var workloads = map[string]string{
	"BOOTUP_DEFAULT": "Default", "3D_FULL_SCREEN": "Games", "POWER_SAVING": "Power saving", "VIDEO": "Video", "VR": "Virtual reality",
	"COMPUTE": "Compute", "WINDOW_3D": "3D in a window",
}

// cardControls are those of the cards that the amdgpu driver runs. It has them as files, that only the
// administrator can write.
func cardControls(h *Host) ([]control, error) {
	all, err := cards(h)
	if err != nil {
		return nil, err
	}
	var out []control
	for _, c := range all {
		out = append(out, c.controls(h)...)
	}
	if len(out) == 0 {
		return nil, Lacks("graphics card with settings")
	}
	return out, nil
}

// reservedMemory is kept by the firmware of a card, where no file of Atmos has it.
const reservedMemory = "reserved_memory"

// tuned is a card that has settings, and what udev and the list of changes know it by.
type tuned struct {
	card
	at, vendor, device string
}

// keep sets files of the card now and for the next start. It is known by its model, as one in a dock may be plugged in
// somewhere else the next time. files are where udev has them, and at is the folder where they are now.
func (t tuned) keep(h *Host, name, was, to, subsystem, kernel, at string, files ...onDevice) error {
	setting := "graphics." + strings.TrimPrefix(t.vendor, "0x") + "-" + strings.TrimPrefix(t.device, "0x") + "." + name
	match := []string{"SUBSYSTEM", subsystem, "KERNEL", kernel, "ATTRS{vendor}", t.vendor, "ATTRS{device}", t.device}
	now := make([]onDevice, len(files))
	for i, f := range files {
		now[i] = onDevice{at + f.file, f.value}
	}
	return lasting(h, setting, was, to, rule(match, files...), now...)
}

// keepCard is keep for a file of the card itself, and keepSensor for those of its sensors.
func (t tuned) keepCard(h *Host, name, was, to, file string) error {
	return t.keep(h, name, was, to, "drm", "card[0-9]*", strings.TrimSuffix(t.dir, "device"), onDevice{"device/" + file, to})
}

func (t tuned) keepSensor(h *Host, name, was, to, sensors string, files ...onDevice) error {
	return t.keep(h, name, was, to, "hwmon", "hwmon[0-9]*", sensors, files...)
}

func (t tuned) speed(h *Host) []control {
	const file = "power_dpm_force_performance_level"
	now, err := trimmed(h, t.dir+"/"+file)
	if err != nil || now == "" {
		return nil
	}
	return []control{{
		name: "speed", label: "Speed", about: "Always fast uses more power, even when idle.", now: now,
		options: withOption(options(automatic, "Automatic", "low", "Always slow", "high", "Always fast"), now, titled(now)),
		write:   func(h *Host, to string) error { return t.keepCard(h, "speed", automatic, to, file) },
	}}
}

func (t tuned) workload(h *Host) []control {
	const file = "pp_power_profile_mode"
	text, _ := h.Text(t.dir + "/" + file)
	var all []Option
	now := ""
	for _, m := range workloadLine.FindAllStringSubmatch(text, -1) {
		if m[3] == "*" {
			now = m[1]
		}
		if m[2] != "CUSTOM" || m[3] == "*" { // that one needs numbers of its own
			all = append(all, Option{Value: m[1], Label: cmp.Or(workloads[m[2]], titled(strings.ToLower(m[2])))})
		}
	}
	if now == "" {
		return nil
	}
	return []control{{
		name: "workload", label: "Tuned for", about: "How soon the card speeds up and slows down.", now: now, options: all,
		write: func(h *Host, to string) error { return t.keepCard(h, "workload", all[0].Value, to, file) },
	}}
}

func (t tuned) powerLimit(h *Host, sensors string) []control {
	now, err := firstNumber(h, sensors+"power1_cap")
	low, noLow := firstNumber(h, sensors+"power1_cap_min")
	high, noHigh := firstNumber(h, sensors+"power1_cap_max")
	if cmp.Or(err, noLow, noHigh) != nil || high <= low {
		return nil
	}
	usual, _ := firstNumber(h, sensors+"power1_cap_default")
	watts := func(v float64) string { return decimal(math.Round(v / 1e6)) }
	return []control{{
		name: "power_limit", label: "Power limit", about: "Less is cooler and quieter, and costs some speed.",
		now: watts(now), low: math.Ceil(low / 1e6), high: math.Floor(high / 1e6), step: 1, unit: " W",
		write: func(h *Host, to string) error {
			return t.keepSensor(h, "power_limit", watts(usual), to, sensors, onDevice{"power1_cap", to + "000000"})
		},
	}}
}

func (t tuned) fan(h *Host, sensors string) []control {
	mode, noMode := firstNumber(h, sensors+"pwm1_enable")
	pace, noPace := firstNumber(h, sensors+"pwm1")
	most, _ := firstNumber(h, sensors+"pwm1_max")
	if cmp.Or(noMode, noPace) != nil || most <= 0 {
		return nil
	}
	percent := math.Round(pace / most * 100)
	manual := func(h *Host, percent float64) error {
		return t.keepSensor(h, "fan", automatic, decimal(percent), sensors,
			onDevice{"pwm1_enable", "1"}, onDevice{"pwm1", decimal(math.Round(percent * most / 100))})
	}
	itself := control{
		name: "automatic_fan", label: "Automatic fan", about: "The fan follows the temperature.", now: onOff(mode != 1),
		write: func(h *Host, to string) error {
			if to == "off" {
				return manual(h, max(percent, slowestFan))
			}
			return t.keepSensor(h, "fan", automatic, automatic, sensors, onDevice{"pwm1_enable", "2"})
		},
	}
	speed := control{
		name: "fan_speed", label: "Fan speed", now: decimal(percent), low: slowestFan, high: 100, step: 1, unit: "%",
		write: func(h *Host, to string) error {
			v, err := strconv.ParseFloat(to, 64)
			if err != nil {
				return err
			}
			return manual(h, v)
		},
	}
	if mode != 1 {
		speed.locked = "Turn off the automatic fan first"
	}
	return []control{itself, speed}
}

func (c card) controls(h *Host) (out []control) {
	t := tuned{card: c, at: c.address(h)}
	t.vendor, _ = trimmed(h, c.dir+"/vendor")
	t.device, _ = trimmed(h, c.dir+"/device")
	if t.at == "" || t.vendor == "" || t.device == "" {
		return nil
	}
	out = slices.Concat(t.speed(h), t.workload(h), c.memory(h))
	if names, _ := h.List(c.dir + "/hwmon"); len(names) > 0 {
		sensors := c.dir + "/hwmon/" + names[0] + "/"
		out = slices.Concat(out, t.powerLimit(h, sensors), t.fan(h, sensors))
	}
	for i := range out {
		out[i].device, out[i].title = t.at, c.name
	}
	return out
}

func (c card) memory(h *Host) []control {
	now, err := trimmed(h, c.dir+"/uma/carveout")
	if err != nil {
		return nil
	}
	text, _ := h.Text(c.dir + "/uma/carveout_options")
	var all []Option
	for _, m := range carveoutLine.FindAllStringSubmatch(text, -1) {
		label := m[3]
		if m[2] != "" {
			label += " (" + strings.ToLower(m[2]) + ")"
		}
		all = append(all, Option{Value: m[1], Label: label})
	}
	if now == "" || len(all) == 0 {
		return nil
	}
	return []control{{
		name: reservedMemory, label: "Reserved memory", now: now, options: all,
		about: "Most games need little. Changes apply after a restart.",
		write: func(h *Host, to string) error {
			return asRoot(h, `printf %s "$2" > "$1"`, "", c.dir+"/uma/carveout", to)
		},
	}}
}

var (
	workloadLine = regexp.MustCompile(`(?m)^\s*(\d+)\s+([A-Z0-9_]+)\s*(\*?)\s*:`)
	carveoutLine = regexp.MustCompile(`(?m)^(\d+):\s*(.*?)\s*\((.+)\)\s*$`)
)

const (
	// slowestFan keeps somebody from cooking the card: it is about what the driver has at rest.
	slowestFan = 30
	automatic  = "auto"
)
