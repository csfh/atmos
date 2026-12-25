package metrics

import (
	"cmp"
	"errors"
	"fmt"
	"maps"
	"os"
	"path"
	"path/filepath"
	"slices"
	"strconv"
	"strings"
	"sync"
	"time"

	. "github.com/csfh/atmos/backend/internal/metric"
)

// day keeps a day in fine steps and a month in coarse ones.
func day() Keep {
	return Record(10*time.Second, 24*time.Hour).ThenAverage(5*time.Minute, 30*24*time.Hour)
}

func init() {
	Register(Timeseries{Name: "memory.usage", Unit: Percent, Every: polled, Keep: day(), Read: One(func(h *Host) (float64, error) {
		used, total, err := memory(h, "MemTotal", "MemAvailable")
		return 100 * used / max(total, 1), err
	})})
	Register(Timeseries{Name: "memory.used", Unit: Bytes, Every: polled, Keep: LatestOnly(), Read: One(func(h *Host) (float64, error) {
		used, _, err := memory(h, "MemTotal", "MemAvailable")
		return used, err
	})})
	Register(Timeseries{Name: "memory.swap_used", Unit: Bytes, Every: polled, Keep: LatestOnly(), Read: One(func(h *Host) (float64, error) {
		used, total, err := memory(h, "SwapTotal", "SwapFree")
		if err == nil && total == 0 {
			err = Absent("no swap")
		}
		return used, err
	})})
	Register(Fact{Name: "memory.swap_total", Read: func(h *Host) (string, error) {
		_, total, err := memory(h, "SwapTotal", "SwapFree")
		if err == nil && total == 0 {
			err = Absent("no swap")
		}
		return size(total), err
	}})
	Register(Fact{Name: "memory.total", Read: func(h *Host) (string, error) {
		_, total, err := memory(h, "MemTotal", "MemAvailable")
		return size(total), err
	}})
	Register(Timeseries{Name: "system.load", Unit: Factor, Every: 5 * time.Second, Keep: day(), Read: One(func(h *Host) (float64, error) {
		return firstNumber(h, "/proc/loadavg")
	})})
	Register(Timeseries{Name: "cpu.frequency", Unit: Hertz, Every: polled, Keep: LatestOnly(), Read: One(cpuFrequency)})
	Register(Timeseries{Name: "disk.read", Unit: BytesPerSecond, Every: polled, Keep: day(), Read: Rate(diskTraffic(5))})
	Register(Timeseries{Name: "disk.written", Unit: BytesPerSecond, Every: polled, Keep: day(), Read: Rate(diskTraffic(9))})
	Register(Timeseries{Name: "sensors.temperature", Unit: Celsius, Every: polled, Keep: day(), Read: Each(sensors("temp", 1000))})
	Register(Timeseries{Name: "sensors.limits", Unit: Celsius, Every: time.Minute, Keep: LatestOnly(), Read: Each(sensorLimits)})
	Register(Timeseries{Name: "sensors.fans", Unit: RPM, Every: polled, Keep: day(), Read: Each(sensors("fan", 1))})
	Register(Timeseries{Name: "gpu.usage", Unit: Percent, Every: polled, Keep: day(), Read: Each(func(h *Host) (map[string]float64, error) {
		return eachCard(h, "gpu_busy_percent")
	})})
	Register(Timeseries{Name: "gpu.memory_used", Unit: Bytes, Every: polled, Keep: LatestOnly(), Read: Each(func(h *Host) (map[string]float64, error) {
		return eachCard(h, "mem_info_vram_used")
	})})
	Register(Timeseries{Name: "gpu.power", Unit: Watts, Every: polled, Keep: day(), Read: Each(gpuPower)})
	Register(Table{
		Name: "system.processes", On: Every(3 * time.Second), Key: "pid",
		Columns: []Column{
			TextColumn("pid"), TextColumn("name"), TextColumn("user"), NumberColumn("cpu", Percent), NumberColumn("memory", Bytes),
			FlagColumn("own"), NumberColumn("parts", Count), TextColumn("app"), TextColumn("icon"),
			TextColumn("folder").Optional(), TextColumn("about").Optional(),
		},
		Read: new(workload).programs,
	})
	for name, signal := range map[string]string{"system.end_process": "-TERM", "system.kill_process": "-KILL"} {
		Offer(Action{Name: name, Takes: []Column{TextColumn("pid")}, Run: func(h *Host, a Args) (string, error) {
			pid, err := strconv.Atoi(a.Text("pid"))
			if err != nil || pid < 2 { // 1 is the system itself, and less is a group
				return "", fmt.Errorf("there is no process %q", a.Text("pid"))
			}
			if pid == os.Getpid() {
				return "", errors.New("Atmos needs this program to make changes. Use `atmos service stop` in a terminal")
			}
			// Asked to close, a program sees to its other processes itself, and may ask about unsaved work
			// first. Stopped at once, it can't.
			if signal == "-TERM" {
				return "The program was asked to close.", notEnded(h.Run("kill", signal, "--", strconv.Itoa(pid)))
			}
			parts := partsOf(h, strconv.Itoa(pid))
			if err := h.Run("kill", signal, "--", strconv.Itoa(pid)); err != nil || len(parts) == 0 {
				return "", notEnded(err)
			}
			// Most end with the first, and that one is gone is no error.
			_ = h.Run("kill", append([]string{signal, "--"}, parts...)...)
			return "", nil
		}})
	}
	Register(Table{
		Name: "network.listening", On: Every(5 * time.Second), Key: "id",
		Columns: []Column{TextColumn("id"), TextColumn("protocol"), NumberColumn("port", Count), TextColumn("address"), TextColumn("program"), TextColumn("app"), TextColumn("service"), FlagColumn("open")},
		Read:    listening,
	})
}

// notEnded says why a program was not ended, in plain words where kill has its own.
func notEnded(err error) error {
	switch {
	case err == nil:
		return nil
	case strings.Contains(err.Error(), "No such process"):
		return errors.New("this program has already ended")
	case strings.Contains(err.Error(), "Operation not permitted"):
		return errors.New("this program belongs to another user")
	}
	return err
}

// memory reads two lines of /proc/meminfo and returns how much of the first is not in the second.
func memory(h *Host, all, free string) (used, total float64, err error) {
	text, err := h.File("/proc/meminfo")
	if err != nil {
		return 0, 0, err
	}
	found := map[string]float64{}
	for l := range strings.Lines(string(text)) {
		name, value, _ := strings.Cut(l, ":")
		if name == all || name == free {
			kilobytes, err := strconv.ParseFloat(strings.TrimSuffix(strings.TrimSpace(value), " kB"), 64)
			if err != nil {
				return 0, 0, fmt.Errorf("/proc/meminfo: %w", err)
			}
			found[name] = kilobytes * 1024
		}
	}
	if len(found) != 2 {
		return 0, 0, fmt.Errorf("/proc/meminfo has no %s and %s", all, free)
	}
	return found[all] - found[free], found[all], nil
}

func size(bytes float64) string {
	unit := 0
	for bytes >= 1024 && unit < 4 {
		bytes, unit = bytes/1024, unit+1
	}
	return strconv.FormatFloat(round(bytes, 1), 'f', -1, 64) + " " + [...]string{"B", "KB", "MB", "GB", "TB"}[unit]
}

// cpuFrequency is the average over the threads.
func cpuFrequency(h *Host) (float64, error) {
	names, err := h.List("/sys/devices/system/cpu/cpufreq")
	total, count := 0.0, 0.0
	for _, name := range names {
		if v, err := firstNumber(h, "/sys/devices/system/cpu/cpufreq/"+name+"/scaling_cur_freq"); err == nil {
			total, count = total+v*1000, count+1
		}
	}
	if err == nil && count == 0 {
		err = Absent("the processor doesn't report its speed")
	}
	return total / max(count, 1), err
}

// diskTraffic sums a column of /proc/diskstats, in sectors of 512 bytes, over whole real disks.
func diskTraffic(column int) func(*Host) (map[string]float64, error) {
	return func(h *Host) (map[string]float64, error) {
		text, err := h.File("/proc/diskstats")
		if err != nil {
			return nil, err
		}
		total := 0.0
		for l := range strings.Lines(string(text)) {
			f := strings.Fields(l)
			// A partition has no entry of its own here, and a virtual disk no device.
			if len(f) <= column || !h.Exists("/sys/block/"+f[2]+"/device") {
				continue
			}
			v, err := strconv.ParseFloat(f[column], 64)
			if err != nil {
				return nil, fmt.Errorf("/proc/diskstats: %w", err)
			}
			total += v * 512
		}
		return map[string]float64{"": total}, nil
	}
}

// chips are the sensors' own names, in words.
var chips = map[string]string{
	"k10temp": "Processor", "coretemp": "Processor", "amdgpu": "Graphics", "nouveau": "Graphics", "nvme": "Disk",
	"acpitz": "Mainboard", "cros_ec": "Mainboard", "thinkpad": "Mainboard", "spd5118": "Memory", "jc42": "Memory",
	"iwlwifi_1": "Wi-Fi",
}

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

func measured(h *Host, kind string) (map[string]sensor, error) {
	const root = "/sys/class/hwmon"
	found, err := h.List(root)
	if err != nil {
		return nil, err
	}
	out := map[string]sensor{}
	// What the firmware has without a label is only for where nothing else knows the mainboard.
	unnamed := map[string]sensor{}
	for _, hwmon := range found {
		dir := path.Join(root, hwmon)
		chip, err := trimmed(h, dir+"/name")
		if err != nil {
			continue
		}
		title, into := chipName(h, dir, chip), out
		if chip == "acpitz" {
			into = unnamed
		}
		files, _ := h.List(dir)
		alone := !slices.Contains(files, kind+"2_input")
		for _, file := range files {
			number, input := strings.CutSuffix(file, "_input")
			if !input || !strings.HasPrefix(number, kind) {
				continue
			}
			v, err := firstNumber(h, dir+"/"+file)
			if err != nil || kind == "temp" && (v <= 0 || v > 150000) { // nothing is connected there
				continue
			}
			name := title
			if label, err := trimmed(h, dir+"/"+number+"_label"); err == nil && label != "" {
				label, _, _ = strings.Cut(label, "@")
				if words, known := sensorLabels[label]; known {
					label = words
				}
				name += " " + label
			} else if number != kind+"1" || kind == "fan" && !alone {
				name += " " + strings.TrimPrefix(number, kind)
			}
			if name = strings.TrimSpace(name); has(into, name) {
				for n := 2; ; n++ {
					if again := fmt.Sprintf("%s (%d)", name, n); !has(into, again) {
						name = again
						break
					}
				}
			}
			into[name] = sensor{v, dir + "/" + number}
		}
	}
	if !slices.ContainsFunc(slices.Collect(maps.Keys(out)), func(name string) bool { return strings.HasPrefix(name, "Mainboard") }) {
		maps.Copy(out, unnamed)
	}
	if len(out) == 0 {
		return nil, Absent(map[string]string{"temp": "no temperature sensor", "fan": "no fan that says how fast it turns"}[kind])
	}
	return out, nil
}

func has(of map[string]sensor, name string) bool {
	_, ok := of[name]
	return ok
}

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

// A process is what the kernel tells of one: its name, the one that started it, and its job, which
// is a number that a shell gives to each command. Then when it began, how long it has kept the processor
// busy, in hundredths of a second, and whether it has memory of its own, as those of the kernel don't.
type process struct {
	name, parent, job, began string
	busy                     float64
	resident                 bool
}

func processOf(h *Host, pid string) (process, bool) {
	stat, err := h.File("/proc/" + pid + "/stat")
	if err != nil {
		return process{}, false // It has ended.
	}
	// 77 (Web Content) S 1 77 …, and the name may have any character.
	before, after, ok := cutLast(string(stat), ")")
	_, name, _ := strings.Cut(before, "(")
	f := strings.Fields(after)
	if !ok || len(f) < 3 {
		return process{}, false
	}
	p := process{name: name, parent: f[1], job: f[2]}
	if len(f) > 21 {
		user, _ := strconv.ParseFloat(f[11], 64)
		system, _ := strconv.ParseFloat(f[12], 64)
		p.busy, p.began, p.resident = user+system, f[19], f[21] != "0"
	}
	return p, true
}

// allProcesses is every process by its number.
func allProcesses(h *Host) map[string]process {
	files, _ := h.List("/proc")
	all := map[string]process{}
	for _, name := range files {
		if _, err := strconv.Atoi(name); err != nil {
			continue
		}
		if p, ok := processOf(h, name); ok {
			all[name] = p
		}
	}
	return all
}

// memoryOf is what a process has in memory, and how much of that it shares with others.
func memoryOf(h *Host, pid string) (resident, shared float64) {
	text, err := h.File("/proc/" + pid + "/statm")
	f := strings.Fields(string(text))
	if err != nil || len(f) < 3 {
		return 0, 0 // It has ended.
	}
	page := float64(os.Getpagesize())
	resident, _ = strconv.ParseFloat(f[1], 64)
	shared, _ = strconv.ParseFloat(f[2], 64)
	return resident * page, shared * page
}

func cutLast(s, sep string) (before, after string, found bool) {
	if i := strings.LastIndex(s, sep); i >= 0 {
		return s[:i], s[i+len(sep):], true
	}
	return s, "", false
}

// runs is the file of the program that a process runs, or "" for one that isn't the user's own.
func runs(h *Host, pid string) string {
	file, _ := os.Readlink(h.Path("/proc/" + pid + "/exe"))
	return file
}

// fileName is what the file is called that a process runs. The process may call itself something
// else, and the file may be gone since an update.
func fileName(h *Host, pid string) string {
	file := strings.TrimSuffix(runs(h, pid), " (deleted)")
	return file[strings.LastIndexByte(file, '/')+1:]
}

// What the kernel itself does begins with this process. In a container it isn't there, and the number is
// that of any other.
const kernelPid, kernelProcess = "2", "kthreadd"

// firstOf is the process that a program began with, for one of its own: a browser has dozens. One
// belongs to the process that started it if it is of the same job and the same program. What a
// shell starts is a job of its own. The kernel has hundreds, one for each thing that it does.
func firstOf(h *Host, all map[string]process, pid string) string {
	if all[pid].parent == kernelPid && all[kernelPid].name == kernelProcess {
		return kernelPid
	}
	for range len(all) {
		p := all[pid]
		parent, known := all[p.parent]
		if !known || p.job == "0" || p.job != parent.job {
			break
		}
		if p.name != parent.name {
			if file := runs(h, pid); file == "" || file != runs(h, p.parent) {
				break
			}
		}
		pid = p.parent
	}
	return pid
}

// windowsProgram is the file of a Windows program that a process runs with Wine, such as
// `C:\Games\Game.exe`, or "" for any other. A part is one that Chromium started to help the first, and is
// told what for.
func windowsProgram(h *Host, pid string) (file string, part bool) {
	if !strings.HasPrefix(fileName(h, pid), "wine") {
		return "", false
	}
	line, err := h.File("/proc/" + pid + "/cmdline")
	if err != nil {
		return "", false // It has ended.
	}
	args := strings.Split(string(line), "\x00")
	if len(args[0]) < 3 || args[0][1:3] != `:\` {
		return "", false
	}
	return args[0], slices.ContainsFunc(args, func(arg string) bool { return strings.HasPrefix(arg, "--type=") })
}

// launcherIcon is the icon of the app that somebody opened to start this Windows program, or what Wine runs beside
// it, or "": all of these have other names than that. The desktop tells its programs, and Wine passes it on. Others
// get it from whatever started them as well, such as all that is run in a terminal, so only here it says what they are.
func launcherIcon(h *Host, pid string) string {
	if _, err := strconv.Atoi(pid); err != nil {
		return ""
	}
	if !strings.HasPrefix(fileName(h, pid), "wine") {
		return ""
	}
	// All of it can hold passwords: nothing but the one variable is looked at.
	environment, _ := h.File("/proc/" + pid + "/environ")
	for variable := range strings.SplitSeq(string(environment), "\x00") {
		file, ok := strings.CutPrefix(variable, "GIO_LAUNCHED_DESKTOP_FILE=")
		if !ok {
			continue
		}
		if !strings.HasSuffix(file, ".desktop") || !slices.Contains(appDirs(h), path.Dir(file)) {
			return ""
		}
		e, _ := readEntry(h, file)
		return e["Icon"]
	}
	return ""
}

// underWine puts the parts of Windows programs under the process that they belong to. Wine starts all of
// them alike, each as a job of its own. Where a program was opened twice, nothing tells whose they are.
func underWine(h *Host, all map[string]process) {
	type program struct{ file, parent string }
	first, parts := map[program][]string{}, map[string]program{}
	for pid, p := range all {
		if p.job == "0" {
			continue
		}
		file, part := windowsProgram(h, pid)
		of := program{file, p.parent}
		switch {
		case file == "":
		case part:
			parts[pid] = of
		default:
			first[of] = append(first[of], pid)
		}
	}
	for pid, of := range parts {
		if only := first[of]; len(only) == 1 {
			main, p := all[only[0]], all[pid]
			p.name, p.parent, p.job = main.name, only[0], main.job
			all[pid] = p
		}
	}
}

// partsOf is the other processes of the program that began with this one.
func partsOf(h *Host, first string) []string {
	all := allProcesses(h)
	underWine(h, all)
	// One may be asked for that is itself a part, and then what is above it is not meant.
	top := all[first]
	top.parent = ""
	all[first] = top
	var parts []string
	for pid := range all {
		if pid != first && firstOf(h, all, pid) == first {
			parts = append(parts, pid)
		}
	}
	slices.Sort(parts)
	return parts
}

// A workload is how busy the processes of a machine were when they were last looked at, by its root. How
// much of the processor one uses is what it was busy since.
type workload struct {
	mu  sync.Mutex
	was map[string]workloadAt
	// about is what services say of themselves, by the file of each.
	about map[string]string
}

type workloadAt struct {
	at  time.Time
	all map[string]process
}

const (
	// A look that is older than this says nothing about now, as nobody has watched since.
	workloadKept = 10 * time.Second
	// The kernel counts in hundredths of a second, so there have to be some.
	workloadApart = 250 * time.Millisecond
)

// programs lists the 40 programs that use the processor most, and then by memory, with the 20 that
// use the most memory if they aren't among those.
func (w *workload) programs(h *Host) ([]Row, error) {
	w.mu.Lock()
	defer w.mu.Unlock()
	look := func() workloadAt {
		at := h.Now
		if !h.Pretending() {
			at = time.Now()
		}
		return workloadAt{at, allProcesses(h)}
	}
	was, now := w.was[h.Path("/")], look()
	if now.at.Sub(was.at) > workloadKept {
		was = now
	}
	if early := workloadApart - now.at.Sub(was.at); early > 0 && !h.Pretending() {
		time.Sleep(early)
		h = h.Fresh()
		now = look()
	}
	if w.was == nil {
		w.was = map[string]workloadAt{}
	}
	w.was[h.Path("/")] = workloadAt{now.at, maps.Clone(now.all)}
	if len(now.all) == 0 {
		return nil, fmt.Errorf("/proc has no processes")
	}
	seconds := now.at.Sub(was.at).Seconds()
	var rows []Row
	shared := map[string]float64{}
	for pid, p := range now.all {
		cpu, resident := 0.0, 0.0
		if seconds > 0 {
			busy := p.busy
			// The number may have been of another one, that has ended.
			if before := was.all[pid]; before.began == p.began {
				busy -= before.busy
			}
			cpu = max(0, busy/seconds)
		}
		if p.resident {
			resident, shared[pid] = memoryOf(h, pid)
		}
		rows = append(rows, Row{"pid": pid, "name": p.name, "cpu": cpu, "memory": resident, "parts": 1.0})
	}
	// Those that do nothing keep their places.
	slices.SortFunc(rows, func(a, b Row) int {
		one, other := a["pid"].(string), b["pid"].(string)
		return cmp.Or(len(one)-len(other), strings.Compare(one, other))
	})
	underWine(h, now.all)
	rows = together(h, rows, now.all, shared)
	slices.SortStableFunc(rows, func(a, b Row) int {
		if d := b["cpu"].(float64) - a["cpu"].(float64); d != 0 {
			return sign(d)
		}
		return sign(b["memory"].(float64) - a["memory"].(float64))
	})
	rows = busiest(rows, 40, 20)
	account, _ := passwd(h)
	looks := programLooks(h)
	var drawn *icons
	for _, row := range rows {
		user := owner(h, row["pid"].(string))
		row["user"], row["own"] = user, len(account) > 0 && account[0] == user
		row["name"] = programName(h, row["pid"].(string), row["name"].(string))
		app := looks(row["name"].(string), fileName(h, row["pid"].(string)))
		if icon := launcherIcon(h, row["pid"].(string)); app.icon == "" && icon != "" {
			if drawn == nil {
				drawn = newIcons(h)
			}
			app.icon = drawn.of(icon)
		}
		row["app"], row["icon"] = app.name, app.icon
		if app.name == "" {
			about := w.serviceAbout(h, row["pid"].(string))
			if script := scriptOf(h, row["pid"].(string), row["name"].(string)); about == "" && script != "" {
				about = "runs " + script
			}
			if about != "" {
				row["about"] = about
			}
		}
	}
	tellApart(h, rows)
	return rows, nil
}

// serviceAbout is what the service says of itself that a program runs in, or "" for one that runs in none. It is
// read once: hardly any changes while it runs.
func (w *workload) serviceAbout(h *Host, pid string) string {
	// 0::/user.slice/user-1000.slice/user@1000.service/app.slice/some.service
	group, err := h.File("/proc/" + pid + "/cgroup")
	at := strings.TrimSpace(string(group))
	unit := at[strings.LastIndex(at, "/")+1:]
	if err != nil || !unitName.MatchString(unit) {
		return ""
	}
	dirs := []string{"/etc/systemd/system/", "/run/systemd/system/", "/usr/lib/systemd/system/"}
	if strings.Contains(at, "/user@") {
		dirs = []string{h.Home(".config/systemd/user") + "/", "/etc/systemd/user/", "/run/systemd/user/", "/usr/lib/systemd/user/"}
	}
	key := h.Path(dirs[0] + unit)
	if about, known := w.about[key]; known {
		return about
	}
	// Several can be started from one file, such as getty@tty1.
	file := unit
	if name, _, ok := strings.Cut(unit, "@"); ok {
		file = name + "@.service"
	}
	about := ""
	for _, dir := range dirs {
		text, _ := h.Text(dir + file)
		if _, after, ok := strings.Cut("\n"+text, "\nDescription="); ok {
			about, _, _ = strings.Cut(after, "\n")
			break
		}
	}
	// What systemd is to fill in says little without that.
	if about = strings.TrimSpace(about); strings.Contains(about, "%") {
		about = ""
	}
	if w.about == nil {
		w.about = map[string]string{}
	}
	w.about[key] = about
	return about
}

// tellApart gives programs of one name the folder that each works in, if that isn't the same one: their numbers
// say nothing of which is which.
func tellApart(h *Host, rows []Row) {
	alike := map[string][]Row{}
	for _, row := range rows {
		if row["own"] == true { // the kernel doesn't tell it of others
			name := cmp.Or(row["app"].(string), row["name"].(string))
			alike[name] = append(alike[name], row)
		}
	}
	for _, those := range alike {
		if len(those) < 2 {
			continue
		}
		folders, several := make([]string, len(those)), false
		for i, row := range those {
			folder, _ := os.Readlink(h.Path("/proc/" + row["pid"].(string) + "/cwd"))
			folder = strings.TrimSuffix(folder, " (deleted)")
			if rest, ok := strings.CutPrefix(folder+"/", h.Home("")+"/"); ok {
				folder = strings.TrimSuffix("~/"+rest, "/")
			}
			folders[i] = folder
			several = several || folder != folders[0]
		}
		for i, row := range those {
			if several && folders[i] != "" {
				row["folder"] = folders[i]
			}
		}
	}
}

// together makes one row of the processes of each program. What a process shares with others is most
// likely shared with the first, and counts once.
func together(h *Host, rows []Row, all map[string]process, shared map[string]float64) []Row {
	byPid := map[string]Row{}
	for _, row := range rows {
		byPid[row["pid"].(string)] = row
	}
	return slices.DeleteFunc(rows, func(row Row) bool {
		pid := row["pid"].(string)
		first := byPid[firstOf(h, all, pid)]
		if first == nil || first["pid"] == pid {
			return false
		}
		first["cpu"] = first["cpu"].(float64) + row["cpu"].(float64)
		first["memory"] = first["memory"].(float64) + max(0, row["memory"].(float64)-shared[pid])
		first["parts"] = first["parts"].(float64) + 1
		return true
	})
}

// busiest is the first rows of all, and of the others those that are among the heaviest, in the same
// order.
func busiest(all []Row, first, heaviest int) []Row {
	if len(all) <= first {
		return all
	}
	heavy := slices.Clone(all)
	slices.SortStableFunc(heavy, func(a, b Row) int { return sign(b["memory"].(float64) - a["memory"].(float64)) })
	least := heavy[min(heaviest, len(heavy))-1]["memory"].(float64)
	out := slices.Clone(all[:first])
	for _, row := range all[first:] {
		if row["memory"].(float64) >= least {
			out = append(out, row)
		}
	}
	return out
}

// programName is the whole name of a program. The kernel keeps no more than 15 bytes of it, so the
// rest comes from what was run: the program itself, or a script that its interpreter was given. A Windows
// program may be called there after what its first thread does, such as CrBrowserMain, and so may what Node
// runs. One that started itself again through /proc/self/exe is called exe.
func programName(h *Host, pid, name string) string {
	if pid == kernelPid && name == kernelProcess {
		return "Linux kernel"
	}
	if file, _ := windowsProgram(h, pid); file != "" {
		return file[strings.LastIndexByte(file, '\\')+1:]
	}
	const first = "MainThread"
	if program, ok := strings.CutSuffix(name, "-"+first); ok && program != "" {
		return program
	}
	if name == "exe" || name == first {
		return cmp.Or(fileName(h, pid), name)
	}
	const kept = 15
	if len(name) != kept {
		return name
	}
	line, err := h.File("/proc/" + pid + "/cmdline")
	if err != nil {
		return name // It has ended.
	}
	for i, arg := range strings.Split(string(line), "\x00") {
		if i > 2 {
			break
		}
		// Some programs write their own line over it, with spaces between what it says.
		rest, ok := strings.CutPrefix(arg[strings.LastIndexByte(strings.SplitN(arg, " -", 2)[0], '/')+1:], name)
		if ok {
			rest, _, _ = strings.Cut(rest, " ")
			return name + rest
		}
	}
	return name
}

// owner is the name of the account that a process runs as. One that is known in a container alone has
// only a number.
func owner(h *Host, pid string) string {
	status, err := h.File("/proc/" + pid + "/status")
	if err != nil {
		return "" // It has ended.
	}
	for l := range strings.Lines(string(status)) {
		// Uid: real, effective, saved, file system. What it may do is up to the effective one.
		if f := strings.Fields(l); len(f) == 5 && f[0] == "Uid:" {
			if account, err := accountOf(h, f[2]); err == nil {
				return account[0]
			}
			return "account " + f[2]
		}
	}
	return ""
}

func sign(v float64) int {
	switch {
	case v > 0:
		return 1
	case v < 0:
		return -1
	}
	return 0
}

// serviceOf is the service in whose group of processes a socket was opened, as ss has it:
// `cgroup:/system.slice/system-cups.slice/cups.service` is cups. A container has a group of its own.
func serviceOf(group string) string {
	unit := group[strings.LastIndex(group, "/")+1:]
	if scope, ok := strings.CutSuffix(unit, ".scope"); ok {
		for begins, what := range map[string]string{"docker-": "Docker container", "libpod-": "Podman container"} {
			if strings.HasPrefix(scope, begins) {
				return what
			}
		}
		return ""
	}
	name, ok := strings.CutSuffix(unit, ".service")
	if !ok {
		return ""
	}
	// Of several started from one, such as sshd@4.
	name, _, _ = strings.Cut(name, "@")
	return strings.ReplaceAll(name, `\x2d`, "-")
}

// waiting is every socket that waits for others, as the kernel lists them, or "" if it doesn't. That is quickly
// read, while ss goes through all files that all programs have open to find whose they are.
func waiting(h *Host) string {
	var all strings.Builder
	for _, list := range []struct{ file, state string }{{"tcp", "0A"}, {"tcp6", "0A"}, {"udp", "07"}, {"udp6", "07"}} {
		text, err := h.Text("/proc/net/" + list.file) // without IPv6 two of them aren't there
		if err != nil {
			return ""
		}
		for l := range strings.Lines(text) {
			// 0: 0100007F:B559 00000000:0000 0A … uid timeout inode, and a socket keeps its inode.
			if f := strings.Fields(l); len(f) > 9 && f[3] == list.state {
				fmt.Fprintln(&all, list.file, f[1], f[7], f[9])
			}
		}
	}
	return all.String()
}

// listening lists the ports that something waits on. Without being root, ss names only the user's
// own programs. Of all others the kernel tells the service.
func listening(h *Host) ([]Row, error) {
	out, err := h.CommandWhile(waiting(h), "ss", "-H", "-tulnp", "--cgroup")
	if err != nil {
		return nil, err
	}
	seen := map[string]Row{}
	named := map[string]bool{}
	looks := programLooks(h)
	for l := range strings.Lines(out) {
		f := strings.Fields(l)
		if len(f) < 6 {
			continue
		}
		at := strings.LastIndex(f[4], ":")
		port, err := strconv.ParseFloat(f[4][at+1:], 64)
		if err != nil {
			continue
		}
		// [fe80::1]%eth0:546 names the interface behind the bracket.
		address, _, _ := strings.Cut(f[4][:at], "%")
		address = strings.Trim(address, "[]")
		program, app, service := "", "", ""
		for _, more := range f[6:] {
			if group, ok := strings.CutPrefix(more, "cgroup:"); ok {
				service = serviceOf(group)
			}
		}
		// There may be a space in the name.
		if parts := strings.SplitN(l, `"`, 3); len(parts) == 3 {
			program = parts[1]
			if _, rest, ok := strings.Cut(parts[2], "pid="); ok {
				pid, _, _ := strings.Cut(rest, ",")
				program = programName(h, pid, program)
				app = looks(program, fileName(h, pid)).name
			}
		}
		local := strings.HasPrefix(address, "127.") || address == "::1"
		where := map[string]string{"0.0.0.0": "Everywhere", "*": "Everywhere", "::": "Everywhere"}[address]
		if where == "" {
			where = address
		}
		if local {
			where = "This machine only"
		}
		if program != "" {
			service = ""
		}
		id := f[0] + " " + f[4][at+1:] + " " + where
		// Several may share a port.
		key := strings.TrimSpace(id + " " + program + service)
		named[id] = named[id] || key != id
		seen[key] = Row{
			"id": key, "protocol": strings.ToUpper(f[0]), "port": port, "address": where, "program": program, "app": app,
			"service": service, "open": !local,
		}
	}
	var rows []Row
	for key, row := range seen {
		// One that has no name is another socket of those that do.
		if !named[key] {
			rows = append(rows, row)
		}
	}
	slices.SortFunc(rows, func(a, b Row) int {
		if d := a["port"].(float64) - b["port"].(float64); d != 0 {
			return sign(d)
		}
		return strings.Compare(a["id"].(string), b["id"].(string))
	})
	return rows, nil
}
