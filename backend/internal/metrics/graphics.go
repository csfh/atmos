package metrics

import (
	"cmp"
	"math"
	"path/filepath"
	"strconv"
	"strings"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Timeseries{Name: "gpu.usage", Unit: Percent, Every: polled, Keep: day(), Read: Each(func(h *Host) (map[string]float64, error) {
		return eachCard(h, "gpu_busy_percent")
	})})
	Register(Timeseries{Name: "gpu.memory_used", Unit: Bytes, Every: polled, Keep: LatestOnly(), Read: Each(func(h *Host) (map[string]float64, error) {
		return eachCard(h, "mem_info_vram_used")
	})})
	Register(Timeseries{Name: "gpu.power", Unit: Watts, Every: polled, Keep: day(), Read: Each(gpuPower)})
}

// address is where the card is plugged in, such as 0000:64:00.0.
func (c card) address(h *Host) string {
	device, err := filepath.EvalSymlinks(h.Path(c.dir))
	if err != nil {
		return ""
	}
	return filepath.Base(device)
}

func (c card) controls(h *Host) []control {
	address := c.address(h)
	vendor, _ := trimmed(h, c.dir+"/vendor")
	device, _ := trimmed(h, c.dir+"/device")
	if address == "" || vendor == "" || device == "" {
		return nil
	}
	// By its model, as one in a dock may be plugged in somewhere else the next time.
	match := func(subsystem, kernel string) []string {
		return []string{"SUBSYSTEM", subsystem, "KERNEL", kernel, "ATTRS{vendor}", vendor, "ATTRS{device}", device}
	}
	var out []control
	add := func(made control) {
		made.device, made.title = address, c.name
		out = append(out, made)
	}
	setting := func(name string) string {
		return "graphics." + strings.TrimPrefix(vendor, "0x") + "-" + strings.TrimPrefix(device, "0x") + "." + name
	}

	if now, err := trimmed(h, c.dir+"/power_dpm_force_performance_level"); err == nil && now != "" {
		const file = "power_dpm_force_performance_level"
		all := withOption(options(automatic, "Automatic", "low", "Always slow", "high", "Always fast"), now, titled(now))
		add(control{
			name: "speed", label: "Speed", about: "Always fast uses more power, even when idle.", now: now, options: all,
			write: func(h *Host, to string) error {
				return lasting(h, setting("speed"), automatic, to, rule(match("drm", "card[0-9]*"), onDevice{"device/" + file, to}), onDevice{c.dir + "/" + file, to})
			},
		})
	}
	if text, err := h.Text(c.dir + "/pp_power_profile_mode"); err == nil {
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
		if now != "" {
			const file = "pp_power_profile_mode"
			add(control{
				name: "workload", label: "Tuned for", about: "How soon the card speeds up and slows down.", now: now, options: all,
				write: func(h *Host, to string) error {
					return lasting(h, setting("workload"), all[0].Value, to, rule(match("drm", "card[0-9]*"), onDevice{"device/" + file, to}), onDevice{c.dir + "/" + file, to})
				},
			})
		}
	}
	if made, ok := c.memory(h); ok {
		add(made)
	}
	names, _ := h.List(c.dir + "/hwmon")
	if len(names) == 0 {
		return out
	}
	sensors := c.dir + "/hwmon/" + names[0] + "/"
	number := func(file string) (float64, bool) { v, err := firstNumber(h, sensors+file); return v, err == nil }
	low, hasLow := number("power1_cap_min")
	high, hasHigh := number("power1_cap_max")
	if now, ok := number("power1_cap"); ok && hasLow && hasHigh && high > low {
		usual, _ := number("power1_cap_default")
		watts := func(v float64) string { return luaValue(math.Round(v / 1e6)) }
		add(control{
			name: "power_limit", label: "Power limit", about: "Less is cooler and quieter, and costs some speed.",
			now: watts(now), low: math.Ceil(low / 1e6), high: math.Floor(high / 1e6), step: 1, unit: " W",
			write: func(h *Host, to string) error {
				micro := to + "000000"
				return lasting(h, setting("power_limit"), watts(usual), to, rule(match("hwmon", "hwmon[0-9]*"), onDevice{"power1_cap", micro}), onDevice{sensors + "power1_cap", micro})
			},
		})
	}
	mode, hasMode := number("pwm1_enable")
	pace, hasPace := number("pwm1")
	most, _ := number("pwm1_max")
	if !hasMode || !hasPace || most <= 0 {
		return out
	}
	percent := math.Round(pace / most * 100)
	raw := func(percent float64) string { return luaValue(math.Round(percent * most / 100)) }
	manual := func(h *Host, percent float64) error {
		now := []onDevice{{"pwm1_enable", "1"}, {"pwm1", raw(percent)}}
		return lasting(h, setting("fan"), automatic, luaValue(percent), rule(match("hwmon", "hwmon[0-9]*"), now...),
			onDevice{sensors + "pwm1_enable", "1"}, onDevice{sensors + "pwm1", raw(percent)})
	}
	add(control{
		name: "automatic_fan", label: "Automatic fan", about: "The fan follows the temperature.", now: onOff(mode != 1),
		write: func(h *Host, to string) error {
			if to == "off" {
				return manual(h, max(percent, slowestFan))
			}
			return lasting(h, setting("fan"), automatic, automatic, "", onDevice{sensors + "pwm1_enable", "2"})
		},
	})
	fan := control{
		name: "fan_speed", label: "Fan speed", now: luaValue(percent), low: slowestFan, high: 100, step: 1, unit: "%",
		write: func(h *Host, to string) error {
			v, err := strconv.ParseFloat(to, 64)
			if err != nil {
				return err
			}
			return manual(h, v)
		},
	}
	if mode != 1 {
		fan.locked = "Turn off the automatic fan first"
	}
	add(fan)
	return out
}

// memory is what the firmware sets aside for a card that shares the memory of the machine.
func (c card) memory(h *Host) (control, bool) {
	now, err := trimmed(h, c.dir+"/uma/carveout")
	if err != nil {
		return control{}, false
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
		return control{}, false
	}
	return control{
		name: "reserved_memory", label: "Reserved memory", now: now, options: all,
		about: "Most games need little. Changes apply after a restart.",
		write: func(h *Host, to string) error {
			return h.Admin("sh", "-c", `printf %s "$2" > "$1"`, "sh", c.dir+"/uma/carveout", to)
		},
	}, true
}

func (c card) node() string { return filepath.Base(filepath.Dir(c.dir)) }

type card struct{ dir, name string }

// cards lists the graphics cards, each with a name for people.
func cards(h *Host) ([]card, error) {
	names, err := h.List("/sys/class/drm")
	if err != nil {
		return nil, err
	}
	var out []card
	for _, name := range names {
		if number, ok := strings.CutPrefix(name, "card"); !ok || strings.ContainsFunc(number, func(r rune) bool { return r < '0' || r > '9' }) {
			continue
		}
		dir := "/sys/class/drm/" + name + "/device"
		out = append(out, card{dir: dir, name: cardName(h, dir, name)})
	}
	if len(out) == 0 {
		return nil, Absent("no graphics card")
	}
	return out, nil
}

// cardName finds a card in what lspci says, by its address.
func cardName(h *Host, dir, fallback string) string {
	device, err := filepath.EvalSymlinks(h.Path(dir))
	if err != nil {
		return fallback
	}
	for _, g := range graphics(h) {
		if g["address"] == filepath.Base(device) {
			return g["name"].(string)
		}
	}
	return fallback
}

func eachCard(h *Host, file string) (map[string]float64, error) {
	all, err := cards(h)
	if err != nil {
		return nil, err
	}
	out := map[string]float64{}
	for _, c := range all {
		if v, err := firstNumber(h, c.dir+"/"+file); err == nil {
			out[c.name] = v
		}
	}
	if len(out) == 0 {
		return nil, Absent("not reported by the graphics driver")
	}
	return out, nil
}

func gpuPower(h *Host) (map[string]float64, error) {
	all, err := cards(h)
	if err != nil {
		return nil, err
	}
	out := map[string]float64{}
	for _, c := range all {
		monitors, _ := h.List(c.dir + "/hwmon")
		for _, m := range monitors {
			for _, file := range []string{"power1_average", "power1_input"} {
				if v, err := firstNumber(h, c.dir+"/hwmon/"+m+"/"+file); err == nil {
					out[c.name] = v / 1e6
					break
				}
			}
		}
	}
	if len(out) == 0 {
		return nil, Absent("not reported by the graphics driver")
	}
	return out, nil
}
