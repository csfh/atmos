package metrics

import (
	"fmt"
	"maps"
	"path"
	"slices"
	"strings"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

func init() {
	Register(Timeseries{Name: "sensors.temperature", Unit: Celsius, Every: polled, Keep: day(), Read: Each(sensors("temp", 1000))})
	Register(Timeseries{Name: "sensors.limits", Unit: Celsius, Every: time.Minute, Keep: LatestOnly(), Read: Each(sensorLimits)})
	Register(Timeseries{Name: "sensors.fans", Unit: RPM, Every: polled, Keep: day(), Read: Each(sensors("fan", 1))})
}

// chips are the sensors' own names, in words.
var chips = map[string]string{
	"k10temp": "Processor", "coretemp": "Processor", "amdgpu": "Graphics", "nouveau": "Graphics", "nvme": "Disk",
	"acpitz": "Mainboard", "cros_ec": "Mainboard", "thinkpad": "Mainboard", "spd5118": "Memory", "jc42": "Memory",
	"iwlwifi_1": "Wi-Fi",
}

// sensorLabels are the kernel's, in words, or "" for one that needs none.
var sensorLabels = map[string]string{
	"Tctl": "", "Tdie": "", "Composite": "", "edge": "", "junction": "hot spot", "mem": "memory", "Package id 0": "",
	"mainboard_power": "power stage", "mainboard_memory": "near memory", "mainboard_ambient": "air", "cpu": "near processor",
	"cpu_virtual": "processor estimate",
}

// chipName tells one disk or graphics card from another by its model, which stays the same when
// the kernel finds them in another order.
func chipName(h *Host, dir, chip string) string {
	switch title := chips[chip]; {
	case title == "Graphics":
		return cardName(h, dir+"/device", title)
	case title == "Disk":
		if model, err := trimmed(h, dir+"/device/model"); err == nil && model != "" {
			return model
		}
		return title
	case title != "":
		return title
	case strings.HasPrefix(chip, "mt79"):
		return "Wi-Fi"
	case strings.HasPrefix(chip, "r8169"), strings.HasPrefix(chip, "enp"):
		return "Network"
	}
	return chip
}

// sensors reads what the kernel's sensor chips measure, by "Chip label".
func sensors(kind string, scale float64) func(*Host) (map[string]float64, error) {
	return func(h *Host) (map[string]float64, error) {
		found, err := measured(h, kind)
		out := map[string]float64{}
		for name, sensor := range found {
			out[name] = sensor.value / scale
		}
		return out, err
	}
}

// sensorLimits reads how hot each of the same sensors may get, for those that say so.
func sensorLimits(h *Host) (map[string]float64, error) {
	found, err := measured(h, "temp")
	if err != nil {
		return nil, err
	}
	out := map[string]float64{}
	for name, sensor := range found {
		// The first is where harm begins, the other what is still fine. Where neither is set, some chips
		// have zero or the most that fits there.
		for _, limit := range []string{"_crit", "_max"} {
			if v, err := firstNumber(h, sensor.file+limit); err == nil && v >= 40000 && v <= 126000 {
				out[name] = v / 1000
				break
			}
		}
	}
	if len(out) == 0 {
		return nil, Absent("no temperature sensor says how hot it may get")
	}
	return out, nil
}

// sensor is what one of them measures, and where its files are: "/sys/class/hwmon/hwmon1/temp1".
type sensor struct {
	value float64
	file  string
}

// measured is what all sensors of a kind measure, "temp" or "fan", by a name for each.
func measured(h *Host, kind string) (map[string]sensor, error) {
	const root = "/sys/class/hwmon"
	found, err := h.List(root)
	if err != nil {
		return nil, err
	}
	out := map[string]sensor{}
	// What the firmware has without a label is only for where nothing else knows the mainboard.
	unnamed := map[string]sensor{}
	mainboard := false
	for _, hwmon := range found {
		dir := path.Join(root, hwmon)
		chip, err := trimmed(h, dir+"/name")
		if err != nil {
			continue
		}
		into := out
		if chip == "acpitz" {
			into = unnamed
		}
		for _, s := range sensorsOf(h, dir, kind) {
			name := unusedName(into, strings.TrimSpace(chipName(h, dir, chip)+" "+s.label))
			into[name] = s.sensor
			mainboard = mainboard || chip != "acpitz" && strings.HasPrefix(name, "Mainboard")
		}
	}
	if !mainboard {
		maps.Copy(out, unnamed)
	}
	if len(out) == 0 {
		return nil, Absent(map[string]string{"temp": "no temperature sensor", "fan": "no fan that says how fast it turns"}[kind])
	}
	return out, nil
}

// labeled is a sensor with what tells it from the others of its chip, or "" for the only one.
type labeled struct {
	sensor
	label string
}

// sensorsOf is the sensors of a kind that a chip has, but for those that nothing is connected to.
func sensorsOf(h *Host, dir, kind string) (all []labeled) {
	files, _ := h.List(dir)
	alone := !slices.Contains(files, kind+"2_input")
	for _, file := range files {
		number, input := strings.CutSuffix(file, "_input")
		if !input || !strings.HasPrefix(number, kind) {
			continue
		}
		v, err := firstNumber(h, dir+"/"+file)
		if err != nil || kind == "temp" && (v <= 0 || v > 150000) {
			continue
		}
		label := ""
		if own, err := trimmed(h, dir+"/"+number+"_label"); err == nil && own != "" {
			label, _, _ = strings.Cut(own, "@")
			if words, known := sensorLabels[label]; known {
				label = words
			}
		} else if number != kind+"1" || kind == "fan" && !alone {
			label = strings.TrimPrefix(number, kind)
		}
		all = append(all, labeled{sensor{v, dir + "/" + number}, label})
	}
	return all
}

// unusedName is a name with a number behind it if another sensor has the name.
func unusedName(of map[string]sensor, name string) string {
	again := name
	for n := 2; ; n++ {
		if _, used := of[again]; !used {
			return again
		}
		again = fmt.Sprintf("%s (%d)", name, n)
	}
}
