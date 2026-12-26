package metrics

import (
	"cmp"
	"errors"
	"fmt"
	"math"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	controls{table: "graphics.controls", action: "graphics.set", every: 5 * time.Second, read: cardControls}.offer()
	Register(Choice{
		Name: "graphics.memory_limit", On: Every(time.Minute), Keep: NoHistory, Others: true,
		Find: memoryLimits,
		Read: func(h *Host) (string, error) {
			if _, err := builtIn(h); err != nil {
				return "", err
			}
			return memoryLimit(h)
		},
		Write: setMemoryLimit,
	})
	Register(Choice{
		Name: "graphics.desktop_card", On: Every(time.Minute), Keep: NoHistory, Others: true,
		Find: desktopCards, Read: desktopCard, Write: setDesktopCard,
	})
}

// workloads are the names that the driver has for what a card is tuned for.
var workloads = map[string]string{
	"BOOTUP_DEFAULT": "Default", "3D_FULL_SCREEN": "Games", "POWER_SAVING": "Power saving", "VIDEO": "Video", "VR": "Virtual reality",
	"COMPUTE": "Compute", "WINDOW_3D": "3D in a window",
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
		return nil, Absent("no graphics card with settings")
	}
	return out, nil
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

// builtIn is the card that shares the memory of the machine.
func builtIn(h *Host) (card, error) {
	all, err := cards(h)
	if err != nil {
		return card{}, err
	}
	for _, c := range all {
		names, _ := h.List(c.dir + "/hwmon")
		for _, name := range names {
			// Only one of those has a sensor for the part between processor and memory.
			if label, _ := trimmed(h, c.dir+"/hwmon/"+name+"/in1_label"); label == "vddnb" {
				return c, nil
			}
		}
	}
	return card{}, Absent("no built-in AMD graphics")
}

const (
	limitName   = "ttm.pages_limit"
	limitGroup  = "atmos-graphics-memory"
	limineMain  = "/etc/default/limine"
	limineParts = "/etc/limine-entry-tool.d/"
	pageSize    = 4096
	gibibyte    = 1 << 30
)

var limitShape = regexp.MustCompile(`(^|[\s"])ttm\.pages_limit=(\d+)`)

// limitedIn is the file with the limit for the next start, the last one if several have it, and how many pages it says.
func limitedIn(h *Host) (file string, pages float64) {
	names, _ := h.List(limineParts)
	var files []string
	for _, name := range names {
		if strings.HasSuffix(name, ".conf") {
			files = append(files, limineParts+name)
		}
	}
	slices.Sort(files)
	for _, at := range append(files, limineMain) {
		text, _ := h.Text(at)
		for l := range strings.Lines(text) {
			if m := limitShape.FindStringSubmatch(l); m != nil && !strings.HasPrefix(strings.TrimSpace(l), "#") {
				file = at
				pages, _ = strconv.ParseFloat(m[2], 64)
			}
		}
	}
	return file, pages
}

const byDefault = "default"

// memoryLimit is in GB, as it is after the next start.
func memoryLimit(h *Host) (string, error) {
	_, pages := limitedIn(h)
	if pages == 0 {
		return byDefault, nil
	}
	return luaValue(round(pages*pageSize/gibibyte, 1)), nil
}

func totalMemory(h *Host) (float64, error) {
	text, err := h.Text("/proc/meminfo")
	if err != nil {
		return 0, err
	}
	for l := range strings.Lines(text) {
		if f := strings.Fields(l); len(f) >= 2 && f[0] == "MemTotal:" {
			v, err := strconv.ParseFloat(f[1], 64)
			return v * 1024, err
		}
	}
	return 0, errors.New("/proc/meminfo has no total")
}

func memoryLimits(h *Host) ([]Option, error) {
	total, err := totalMemory(h)
	if err != nil {
		return nil, err
	}
	all := options(byDefault, "Default (half of the memory)")
	for _, share := range []float64{0.625, 0.75, 0.875} {
		// The rest is for the system and the programs.
		if gb := math.Floor(total / gibibyte * share); total/gibibyte-gb >= 4 {
			all = append(all, Option{Value: luaValue(gb), Label: fmt.Sprintf("%.0f GB", gb)})
		}
	}
	now, err := memoryLimit(h)
	all = withOption(all, now, now+" GB")
	size := func(o Option) float64 { gb, _ := strconv.ParseFloat(o.Value, 64); return gb } // the default is first
	slices.SortStableFunc(all, func(a, b Option) int { return cmp.Compare(size(a), size(b)) })
	return all, err
}

// setMemoryLimit changes the line that has it, wherever that is, as the last one counts. It takes a while: the boot
// images have the kernel's options in them.
func setMemoryLimit(h *Host, to string) error {
	if !h.Has("omarchy-boot-cmdline") {
		return Absent("this Omarchy can't change the kernel's options")
	}
	file, _ := limitedIn(h)
	pages := ""
	if to != byDefault {
		gb, err := strconv.ParseFloat(to, 64)
		if err != nil || gb < 1 {
			return fmt.Errorf("%q is not a size in GB", to)
		}
		pages = limitName + "=" + strconv.FormatFloat(math.Round(gb*gibibyte/pageSize), 'f', 0, 64)
	}
	ours := limineParts + limitGroup + ".conf"
	change := ""
	switch {
	case file == "" && pages == "":
		return nil
	case file == "" || file == ours:
		change = "omarchy-boot-cmdline unset " + limitGroup
		if pages != "" {
			change = "omarchy-boot-cmdline set " + limitGroup + " " + pages
		}
	default:
		change = `sed -i -E 's/ ?ttm\.pages_limit=[0-9]+//g' ` + file
		if pages != "" {
			change = `sed -i -E 's/ttm\.pages_limit=[0-9]+/` + pages + `/g' ` + file
		}
	}
	return h.Admin("sh", "-c", "PATH=/usr/bin:/usr/sbin && "+change+" && omarchy-boot-rebuild")
}

const (
	drmDevices  = "AQ_DRM_DEVICES"
	desktopFile = ".config/uwsm/env.d/90-atmos-graphics.conf"
)

// links are the names that udev gives the cards, by the card. One with a colon is of no use, as that stands between two.
func cardLinks(h *Host) map[string]string {
	out := map[string]string{}
	names, _ := h.List("/dev/dri")
	for _, name := range names {
		at, err := filepath.EvalSymlinks(h.Path("/dev/dri/" + name))
		if node := filepath.Base(at); err == nil && node != name && strings.HasPrefix(node, "card") && !strings.Contains(name, ":") {
			if _, had := out[node]; !had || strings.HasPrefix(name, "atmos-") {
				out[node] = "/dev/dri/" + name
			}
		}
	}
	return out
}

func (c card) node() string { return filepath.Base(filepath.Dir(c.dir)) }

func desktopCards(h *Host) ([]Option, error) {
	all, err := cards(h)
	if err != nil {
		return nil, err
	}
	if len(all) < 2 {
		return nil, Absent("only one graphics card")
	}
	out := options(automatic, "Automatic")
	if now, err := desktopCard(h); err == nil && now != automatic && !h.Exists(h.Home(desktopFile)) {
		out = nil // a file of the user's says which, and goes on to do so
	}
	for _, c := range all {
		out = append(out, Option{Value: c.address(h), Label: c.name})
	}
	return out, nil
}

// desktopCard is the first of the list that the desktop is started with.
func desktopCard(h *Host) (string, error) {
	all, err := cards(h)
	if err != nil {
		return "", err
	}
	if len(all) < 2 {
		return "", Absent("only one graphics card")
	}
	var list string
	folder := h.Home(filepath.Dir(desktopFile))
	names, _ := h.List(folder)
	slices.Sort(names)
	for _, name := range names {
		text, _ := h.Text(folder + "/" + name)
		for l := range strings.Lines(text) {
			if m := shellLine.FindStringSubmatch(strings.TrimSpace(l)); m != nil && m[1] == drmDevices {
				list = strings.Trim(m[2], `"'`)
			}
		}
	}
	first, _, _ := strings.Cut(list, ":")
	if first == "" {
		return automatic, nil
	}
	at, err := filepath.EvalSymlinks(h.Path(first))
	for _, c := range all {
		if err == nil && c.node() == filepath.Base(at) {
			return c.address(h), nil
		}
	}
	return first, nil
}

// setDesktopCard counts from the next login. The other cards stay in the list: a desktop has to start when the one
// in the dock isn't there.
func setDesktopCard(h *Host, to string) error {
	file := h.Home(desktopFile)
	if to == automatic {
		return h.Edit(file, func(string) (string, error) { return "", nil })
	}
	all, err := cards(h)
	if err != nil {
		return err
	}
	first := slices.IndexFunc(all, func(c card) bool { return c.address(h) == to })
	if first < 0 {
		return errors.New("this graphics card is no longer there")
	}
	all = slices.Concat(all[first:first+1], all[:first], all[first+1:])
	links := cardLinks(h)
	var list, rules []string
	for _, c := range all {
		link := links[c.node()]
		if link == "" {
			slot := strings.NewReplacer(":", "-", ".", "-").Replace(c.address(h))
			link = "/dev/dri/atmos-" + slot
			rules = append(rules, fmt.Sprintf(`SUBSYSTEM=="drm", KERNEL=="card[0-9]*", KERNELS=="%s", SYMLINK+="dri/atmos-%s"`, c.address(h), slot))
		}
		list = append(list, link)
	}
	if len(rules) > 0 {
		text, err := h.Text(deviceRules)
		if err != nil {
			return err
		}
		for i, r := range rules {
			text = withRule(text, fmt.Sprintf("graphics.name%d", i), "none", "named", r)
		}
		if _, err := h.Do(Do{
			Name: "sh", Args: []string{"-c", "cat > " + deviceRules + " && chmod 644 " + deviceRules + " && udevadm control --reload && udevadm trigger --settle --subsystem-match=drm"},
			Input: text, Admin: true,
		}); err != nil {
			return err
		}
	}
	return h.Edit(file, func(string) (string, error) {
		return "# Written by Atmos: the card that draws the desktop comes first.\nexport " + drmDevices + "=" + strings.Join(list, ":") + "\n", nil
	})
}
