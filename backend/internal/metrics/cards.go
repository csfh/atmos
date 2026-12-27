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

const (
	// limitInGroup gets what omarchy-boot-cmdline takes.
	limitInGroup = `omarchy-boot-cmdline "$@" && omarchy-boot-rebuild`
	// limitInFile gets a file, and what the limit in it becomes, where \1 is the space before it.
	limitInFile = `sed -i -E "s/( ?)ttm\.pages_limit=[0-9]+/$2/g" "$1" && omarchy-boot-rebuild`
)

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
	elsewhere := file != "" && file != ours
	switch {
	case file == "" && pages == "":
		return nil
	case elsewhere && pages == "":
		return asRoot(h, limitInFile, "", file, "")
	case elsewhere:
		return asRoot(h, limitInFile, "", file, `\1`+pages)
	case pages == "":
		return asRoot(h, limitInGroup, "", "unset", limitGroup)
	}
	return asRoot(h, limitInGroup, "", "set", limitGroup, pages)
}

const (
	drmDevices  = "AQ_DRM_DEVICES"
	desktopFile = ".config/uwsm/env.d/90-atmos-graphics.conf"
)

// cardLinks are the names that udev gives the cards, by the card. One with a colon is of no use, as that stands between two.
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

// errOneCard is that there is nothing to choose.
var errOneCard = Absent("only one graphics card")

func desktopCards(h *Host) ([]Option, error) {
	all, err := cards(h)
	if err != nil {
		return nil, err
	}
	if len(all) < 2 {
		return nil, errOneCard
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
		return "", errOneCard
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
	if len(all) < 2 {
		return errOneCard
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
		const andName = ` && udevadm control --reload && udevadm trigger --settle --subsystem-match=drm`
		if err := asRoot(h, writeFile+andName, text, deviceRules); err != nil {
			return err
		}
	}
	return h.Edit(file, func(string) (string, error) {
		return "# Written by Atmos: the card that draws the desktop comes first.\nexport " + drmDevices + "=" + strings.Join(list, ":") + "\n", nil
	})
}

// reservedMemory is kept by the firmware of a card, where no file of Atmos has it.
const reservedMemory = "reserved_memory"

// tuned is a card that has settings, and what udev and the list of changes know it by.
type tuned struct {
	card
	at, vendor, device string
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
	watts := func(v float64) string { return luaValue(math.Round(v / 1e6)) }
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
		return t.keepSensor(h, "fan", automatic, luaValue(percent), sensors,
			onDevice{"pwm1_enable", "1"}, onDevice{"pwm1", luaValue(math.Round(percent * most / 100))})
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
		speed.locked = "Turn off the automatic fan first"
	}
	return []control{itself, speed}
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
