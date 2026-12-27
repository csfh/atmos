package metrics

import (
	"cmp"
	"encoding/json"
	"fmt"
	"regexp"
	"strconv"
	"strings"
	"sync"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Fact{Name: "hardware.model", Read: hardwareModel})
	Register(Fact{Name: "hardware.form", Read: hardwareForm})
	Register(Fact{Name: "hardware.bios", Read: hardwareBIOS})
	Register(Fact{Name: "hardware.processor", Read: processor})
	Register(Fact{Name: "hardware.threads", Read: func(h *Host) (string, error) {
		cores, threads, err := processorParts(h)
		if cores == 0 {
			return fmt.Sprintf("%d threads", threads), err
		}
		return fmt.Sprintf("%d cores, %d threads", cores, threads), err
	}})
	// What system.load is measured by.
	Register(Timeseries{Name: "cpu.threads", Unit: Count, Every: time.Hour, Keep: LatestOnly(), Read: One(func(h *Host) (float64, error) {
		_, threads, err := processorParts(h)
		return float64(threads), err
	})})
	Register(Fact{Name: "hardware.mainboard", Read: func(h *Host) (string, error) {
		name, err := fromMaker(h, "board_vendor", "board_name")
		if err != nil {
			return "", err
		}
		if version, err := dmi(h, "board_version"); err == nil {
			name += " (" + version + ")"
		}
		return name, nil
	}})
	Register(Table{
		Name: "hardware.memory", On: Every(time.Hour), Key: "slot",
		Columns: []Column{TextColumn("slot"), NumberColumn("size", Bytes), TextColumn("kind"), TextColumn("speed"), TextColumn("maker")},
		Read:    memoryModules,
	})
	Register(Table{
		Name: "hardware.graphics", On: Every(time.Hour), Key: "address",
		Columns: []Column{TextColumn("address"), TextColumn("name"), TextColumn("driver"), NumberColumn("memory", Bytes).Optional(), TextColumn("version").Optional()},
		Read: func(h *Host) ([]Row, error) {
			rows := graphics(h)
			if len(rows) == 0 {
				return nil, Lacks("graphics card")
			}
			return rows, nil
		},
	})
	Register(Fact{Name: "drivers.mesa", Read: func(h *Host) (string, error) {
		if version := packageVersion(h, "mesa"); version != "" {
			return version, nil
		}
		return "", Absent("not installed")
	}})
	Register(Table{
		Name: "drivers.firmware", On: Every(6 * time.Hour), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("name"), TextColumn("version"), TextColumn("available")},
		Read:    firmware, Within: 25 * time.Second,
	})
	Offer(Action{Name: "drivers.update_firmware", Run: func(h *Host, _ Args) (string, error) {
		return "Continue in the terminal window that opens.", inTerminal(h, "omarchy-update-firmware")
	}})
}

// processorParts is how many cores all processors have together, or 0 where they don't say, and how many threads.
func processorParts(h *Host) (cores, threads int, err error) {
	out, err := h.File("/proc/cpuinfo")
	all, socket := map[string]bool{}, ""
	for l := range strings.Lines(string(out)) {
		name, value, _ := strings.Cut(l, ":")
		switch strings.TrimSpace(name) {
		case "processor":
			threads++
		case "physical id":
			socket = value
		case "core id":
			all[socket+value] = true
		}
	}
	return len(all), threads, err
}

func processor(h *Host) (string, error) {
	text, err := h.File("/proc/cpuinfo")
	if err != nil {
		return "", err
	}
	for l := range strings.Lines(string(text)) {
		if name, value, _ := strings.Cut(l, ":"); strings.TrimSpace(name) == "model name" {
			return processorName(value), nil
		}
	}
	return "", Absent("the processor doesn't report its name")
}

var (
	processorMarks = regexp.MustCompile(`(?i)\((r|tm|c)\)`)
	// The graphics, the speed and the number of cores are told by themselves.
	processorRest = regexp.MustCompile(`(?i)\s+((w/|with radeon|@|cpu @|(\d+|dual|quad|six|eight|twelve|sixteen)-core\b).*|processor)$`)
)

// processorName is what a processor is called, without what else its maker writes there.
func processorName(told string) string {
	name := strings.Join(strings.Fields(processorMarks.ReplaceAllString(told, "")), " ")
	return cmp.Or(processorRest.ReplaceAllString(name, ""), name)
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

var pciGraphics = regexp.MustCompile(`^(\S+) [^\[]*\[03\w\w\]: (.*?)(?: \[\w{4}:\w{4}\].*)?$`)

var pci sync.Map

// graphics lists the graphics cards that lspci finds. It is asked once in a while: live readings
// need the names every time, and cards seldom change.
func graphics(h *Host) []Row {
	if had, ok := pci.Load(h.Path("/")); ok && h.Now.Sub(had.(seen).at) < time.Hour {
		return had.(seen).rows
	}
	out, err := h.Command("lspci", "-Dnnk", "-d", "::03xx")
	if err != nil {
		return nil
	}
	rows := graphicsFrom(h, out)
	pci.Store(h.Path("/"), seen{h.Now, rows})
	return rows
}

type seen struct {
	at   time.Time
	rows []Row
}

func graphicsFrom(h *Host, out string) []Row {
	var rows []Row
	for l := range strings.Lines(out) {
		l = strings.TrimRight(l, "\n")
		if found := pciGraphics.FindStringSubmatch(l); found != nil {
			row := Row{"address": found[1], "name": cardTitle(found[2]), "driver": ""}
			if v, err := firstNumber(h, "/sys/bus/pci/devices/"+found[1]+"/mem_info_vram_total"); err == nil {
				row["memory"] = v
			}
			rows = append(rows, row)
		} else if driver, ok := strings.CutPrefix(strings.TrimSpace(l), "Kernel driver in use: "); ok && len(rows) > 0 {
			rows[len(rows)-1]["driver"] = driver
			// Those of the kernel have none of their own.
			if version, _ := trimmed(h, "/sys/module/"+strings.ReplaceAll(driver, "-", "_")+"/version"); version != "" {
				rows[len(rows)-1]["version"] = version
			}
		}
	}
	return rows
}

// cardTitle turns "Advanced Micro Devices, Inc. [AMD/ATI] Navi 21 [Radeon RX 6900 XT]" into
// "AMD Radeon RX 6900 XT".
func cardTitle(name string) string {
	maker, _, _ := strings.Cut(name, " ")
	for word, short := range map[string]string{"AMD": "AMD", "NVIDIA": "NVIDIA", "Intel": "Intel"} {
		if strings.Contains(name, word) {
			maker = short
		}
	}
	if open := strings.LastIndex(name, "["); open >= 0 && strings.HasSuffix(name, "]") {
		name, _, _ = strings.Cut(name[open+1:len(name)-1], " / ")
	}
	if strings.HasPrefix(name, maker) {
		return name
	}
	return maker + " " + name
}

// firmware lists the devices that fwupd has an update for.
func firmware(h *Host) ([]Row, error) {
	out, err := h.Slow(20*time.Second, "fwupdmgr", "get-updates", "--json")
	if err != nil {
		return nil, err
	}
	var all struct {
		Devices []struct {
			DeviceId, Name, Version string
			Releases                []struct{ Version string }
		}
	}
	if err := json.Unmarshal([]byte(out), &all); err != nil {
		return nil, fmt.Errorf("fwupdmgr: %w", err)
	}
	var rows []Row
	for _, d := range all.Devices {
		if len(d.Releases) > 0 {
			rows = append(rows, Row{"id": d.DeviceId, "name": d.Name, "version": d.Version, "available": d.Releases[0].Version})
		}
	}
	return rows, nil
}

func hardwareModel(h *Host) (string, error) { return fromMaker(h, "sys_vendor", "product_name") }

// fromMaker is what something is called, with who made it. Some makers have their name in it already.
func fromMaker(h *Host, vendor, product string) (string, error) {
	name, err := dmi(h, product)
	if err != nil {
		return "", err
	}
	if vendor, err := dmi(h, vendor); err == nil && !strings.HasPrefix(name, vendor) {
		return vendor + " " + name, nil
	}
	return name, nil
}

func hardwareBIOS(h *Host) (string, error) {
	version, err := dmi(h, "bios_version")
	if err != nil {
		return "", err
	}
	if date, err := dmi(h, "bios_date"); err == nil {
		return version + " (" + firmwareDate(date) + ")", nil
	}
	return version, nil
}

// firmwareDate writes the date of a firmware, which is always month/day/year, so that nobody takes
// the month for the day.
func firmwareDate(date string) string {
	for _, layout := range []string{"01/02/2006", "01/02/06"} {
		if t, err := time.Parse(layout, date); err == nil {
			return t.Format(time.DateOnly)
		}
	}
	return date
}

// hardwareForm is what kind of machine it is, by the number that the firmware has for its case.
func hardwareForm(h *Host) (string, error) {
	number, err := dmi(h, "chassis_type")
	if err != nil {
		return "", err
	}
	switch number {
	case "8", "9", "10", "14", "31", "32": // Portable to detachable.
		return "Laptop", nil
	case "3", "5", "6", "7", "17", "23", "28": // Servers, too.
		return "Desktop", nil
	case "4", "15", "16", "35", "36":
		return "Mini PC", nil
	case "13":
		return "All-in-one", nil
	}
	return "", Absent("not reported by the manufacturer")
}

// dmi reads what the maker wrote into the firmware, unless they left the placeholder.
func dmi(h *Host, name string) (string, error) {
	b, err := h.File("/sys/class/dmi/id/" + name)
	if err != nil {
		return "", err
	}
	v := strings.TrimSpace(string(b))
	switch strings.ToLower(v) {
	case "", "default string", "to be filled by o.e.m.", "system product name", "system manufacturer":
		return "", Absent("not provided by the manufacturer")
	}
	return v, nil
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
